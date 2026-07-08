//! The render engine: a dedicated render thread that owns the terminal and
//! re-renders when woken.
//!
//! Logic (signal `set`, key dispatch, handlers) is NON-BLOCKING: it changes
//! state, marks dirty, and wakes the render thread via [`notify`]; it never
//! renders itself. The render thread is the sole terminal writer and coalesces
//! bursts of changes into one frame. It sleeps (0% CPU) while idle. State is
//! shared via `Arc`/`Mutex`, so this is all thread-safe.

use std::any::Any;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::console::Color;

use super::buffer::Buffer;
use super::animation::Animation;
use super::interval::Interval;
use super::change_args::ChangeArgs;
use super::click_args::ClickArgs;
use super::easing::Easing;
use super::event::Event;
use super::event_args::EventArgs;
use super::event_control::EventControl;
use super::focusable::Focusable;
use super::hover_args::HoverArgs;
use super::key_args::KeyArgs;
use super::layout::{self, Hit, Layout, Rect, ScrollTarget, TabRegion};
use super::tab_args::TabArgs;
use super::mouse_down_args::MouseDownArgs;
use super::mouse_move_args::MouseMoveArgs;
use super::mouse_up_args::MouseUpArgs;
use super::scroll_behavior::ScrollBehavior;
use super::position::Position;
use super::render;
use super::signal::Signal;
use super::ui::{Handler, Ui};
use crate::console::{Key, KeyPress, MouseAction, MouseButton, MouseInput};
use crate::raw;

/// Buffers for the active frame.
struct State {
    front: Buffer,
    back: Buffer,
    out: String,
}

/// The view function: produces the current UI tree from reactive state.
type View = Box<dyn Fn() -> Ui + Send>;

/// Interactive elements from the last render and the current focus.
struct Interaction {
    hits: Vec<Hit>,
    focused: Option<usize>,
    /// Whether the current focus was reached by KEYBOARD (Tab / Shift+Tab). Only
    /// then is focus shown visually (the `:focus-visible` idea); mouse and
    /// programmatic focus still focus for typing but draw no focus ring/colors.
    focus_visible: bool,
    /// Hit currently under the mouse (for Hover enter/leave gating).
    hovered: Option<usize>,
    /// Hit a mouse button was pressed on (to detect a click on release).
    pressed: Option<usize>,
}

/// Wake state shared with the render thread.
struct Wake {
    running: bool,
    dirty: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static VIEW: Mutex<Option<View>> = Mutex::new(None);
static INTERACTION: Mutex<Option<Interaction>> = Mutex::new(None);
static WAKE: Mutex<Wake> = Mutex::new(Wake { running: false, dirty: false });
static WAKE_CV: Condvar = Condvar::new();
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
/// The resize-watcher thread (polls the terminal size and wakes a render on change).
static WATCH_THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// How often the resize watcher polls the terminal size.
const WATCH_INTERVAL: Duration = Duration::from_millis(100);

/// When the current hover began, for the tooltip delay: a titled element must be
/// rested on for [`TOOLTIP_DELAY`] before its tooltip appears.
static HOVER_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
/// Tooltip colors: black text on a white background.
const TOOLTIP_FG: crate::console::Color = crate::console::Color::Black;
const TOOLTIP_BG: crate::console::Color = crate::console::Color::White;
/// How long the mouse must rest on a titled element before its tooltip shows.
const TOOLTIP_DELAY: Duration = Duration::from_millis(500);

/// Scroll offsets `(x, y)` per scroll-panel id (framework-managed scroll state).
static SCROLL: Mutex<Option<std::collections::HashMap<String, (u16, u16)>>> = Mutex::new(None);

/// Ids of `autofocus` elements present in the last render, so an element is
/// focused only when it FIRST appears (not re-focused every frame).
static AUTOFOCUS_SEEN: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);

/// An image's view state: zoom percent and pan `(x, y)` in pixels.
type ImageState = (u16, (i32, i32));

/// Per-image view state keyed by the image element's id (framework-managed, like
/// scroll offsets).
static IMAGE: Mutex<Option<std::collections::HashMap<String, ImageState>>> = Mutex::new(None);

/// The `(zoom_percent, pan)` for image `id`, or the default `(100, (0, 0))`.
pub(crate) fn image_view(id: &str) -> (u16, (i32, i32)) {
    lock(&IMAGE).as_ref().and_then(|map| map.get(id).copied()).unwrap_or((100, (0, 0)))
}

/// Store the view state for image `id`.
pub(crate) fn set_image_view(id: &str, zoom: u16, pan: (i32, i32)) {
    lock(&IMAGE)
        .get_or_insert_with(std::collections::HashMap::new)
        .insert(id.to_owned(), (zoom, pan));
}

/// Running animation animations.
static ANIM: Mutex<Vec<Anim>> = Mutex::new(Vec::new());
/// Next animation id.
static ANIM_ID: Mutex<u64> = Mutex::new(0);
/// Session start, for the marquee (infinite-loop) clock.
static CLOCK: Mutex<Option<Instant>> = Mutex::new(None);
/// Set during a render if a marquee element was drawn (keeps the clock ticking).
static ANIMATING: AtomicBool = AtomicBool::new(false);

/// A running animation: interpolate `from`..`to` over `duration`, calling `set`.
struct Anim {
    id: u64,
    start: Instant,
    duration: Duration,
    from: f32,
    to: f32,
    easing: Easing,
    set: Box<dyn Fn(f32) + Send>,
}

/// Milliseconds since the session started (for marquee phase). `0` if inactive.
pub(crate) fn clock_ms() -> u64 {
    lock(&CLOCK).map_or(0, |start| u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX))
}

/// Note that a marquee was drawn this frame, so the render loop keeps ticking.
pub(crate) fn mark_animating() {
    ANIMATING.store(true, Ordering::Relaxed);
}

/// Whether the render loop should keep ticking (active animations or a marquee).
fn ticking() -> bool {
    ANIMATING.load(Ordering::Relaxed) || !lock(&ANIM).is_empty()
}

/// Per-`id` color-transition animation state (for [`Style::color_transition`]).
static COLOR_ANIM: Mutex<Option<std::collections::HashMap<String, ColorAnimation>>> = Mutex::new(None);

/// A running color animation for one channel (fg or bg): interpolate `from`..`to`.
#[derive(Clone, Copy)]
struct Channel {
    from: (u8, u8, u8),
    to: (u8, u8, u8),
    start: Instant,
    duration_ms: u64,
}

/// Number of color-bearing style fields a `color_transition` animates, in the
/// order used by [`animate_color`]: foreground, background, border, shadow.
pub(crate) const COLOR_CHANNELS: usize = 4;

/// One running animation per color-bearing field of an element (see
/// [`COLOR_CHANNELS`]). A `None` slot is a field that is currently unset.
struct ColorAnimation {
    channels: [Option<Channel>; COLOR_CHANNELS],
}

/// `a`..`b` interpolated `num/den` of the way, per channel, in integer math.
fn lerp_rgb(start: (u8, u8, u8), end: (u8, u8, u8), num: u64, den: u64) -> (u8, u8, u8) {
    let mix = |from: u8, to: u8| -> u8 {
        if den == 0 {
            return to;
        }
        let (from, to) = (i64::from(from), i64::from(to));
        let num = i64::try_from(num.min(den)).unwrap_or(i64::MAX);
        let den = i64::try_from(den).unwrap_or(1);
        let value = from + (to - from) * num / den;
        u8::try_from(value.clamp(0, 255)).unwrap_or(0)
    };
    (mix(start.0, end.0), mix(start.1, end.1), mix(start.2, end.2))
}

/// The channel's current (interpolated) color for this instant.
fn channel_now(ch: &Channel) -> (u8, u8, u8) {
    let elapsed = u64::try_from(ch.start.elapsed().as_millis()).unwrap_or(u64::MAX);
    lerp_rgb(ch.from, ch.to, elapsed, ch.duration_ms)
}

/// Advance one channel toward `target`; returns the color to render now, and keeps
/// the render loop ticking while the animation is still moving.
fn drive_channel(slot: &mut Option<Channel>, target: (u8, u8, u8), duration_ms: u64) -> (u8, u8, u8) {
    match slot {
        // First appearance: snap (no transition on initial layout).
        None => {
            *slot = Some(Channel { from: target, to: target, start: now_instant(), duration_ms });
            target
        }
        Some(ch) => {
            if ch.to == target {
                ch.duration_ms = duration_ms;
            } else {
                // Target changed: continue smoothly from the current displayed color.
                let current = channel_now(ch);
                *ch = Channel { from: current, to: target, start: now_instant(), duration_ms };
            }
            let current = channel_now(ch);
            if current != ch.to {
                mark_animating();
            }
            current
        }
    }
}

/// A monotonic `Instant` for animation timing (the marquee clock's start is fine too;
/// a fresh `Instant::now` keeps it simple and is only read for elapsed deltas).
fn now_instant() -> Instant {
    Instant::now()
}

/// Animate an element's color fields toward their targets over `duration`, keyed
/// by `id`. `targets` are the current-state colors in [`COLOR_CHANNELS`] order
/// (foreground, background, border, shadow); returns the colors to render this
/// frame (interpolated mid-transition), in the same order. An unset target both
/// renders as `None` and resets its channel so a later value starts fresh.
pub(crate) fn animate_color(
    id: &str,
    targets: [Option<Color>; COLOR_CHANNELS],
    duration: Duration,
) -> [Option<Color>; COLOR_CHANNELS] {
    let ms = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
    let mut guard = lock(&COLOR_ANIM);
    let map = guard.get_or_insert_with(std::collections::HashMap::new);
    let entry = map
        .entry(id.to_owned())
        .or_insert(ColorAnimation { channels: [None; COLOR_CHANNELS] });
    let mut out = [None; COLOR_CHANNELS];
    for ((channel, target), slot) in
        entry.channels.iter_mut().zip(targets).zip(out.iter_mut())
    {
        match target {
            Some(color) => {
                let rgb = drive_channel(channel, color.to_rgb(), ms);
                *slot = Some(Color::Rgb(rgb.0, rgb.1, rgb.2));
            }
            // No current target: reset so a later value starts from it, not a stale animation.
            None => *channel = None,
        }
    }
    out
}

/// Start an animation that drives `signal` from `from` to `to` over `duration`.
#[must_use]
pub fn animate(
    signal: &Signal<f32>,
    from: f32,
    to: f32,
    duration: Duration,
    easing: Easing,
) -> Animation {
    let id = {
        let mut next = lock(&ANIM_ID);
        *next = next.saturating_add(1);
        *next
    };
    let signal = *signal;
    lock(&ANIM).push(Anim {
        id,
        start: Instant::now(),
        duration,
        from,
        to,
        easing,
        set: Box::new(move |value| signal.set(value)),
    });
    notify();
    Animation { id }
}

/// Stop the animation with `id` (leaving its signal at the current value).
pub(crate) fn cancel_animation(id: u64) {
    lock(&ANIM).retain(|anim| anim.id != id);
}

/// Advance every animation to the current time, setting its signal; drop finished
/// ones. Called once per frame on the render thread.
fn advance_animations() {
    let now = Instant::now();
    let mut anims = lock(&ANIM);
    for anim in anims.iter() {
        let seconds = anim.duration.as_secs_f32();
        let progress = if seconds > 0.0 {
            now.duration_since(anim.start).as_secs_f32() / seconds
        } else {
            1.0
        };
        let value = (anim.to - anim.from).mul_add(anim.easing.apply(progress), anim.from);
        (anim.set)(value);
    }
    anims.retain(|anim| {
        let seconds = anim.duration.as_secs_f32();
        seconds > 0.0 && now.duration_since(anim.start).as_secs_f32() < seconds
    });
}

/// The stored scroll offset for `id`, or `(0, 0)`.
pub(crate) fn scroll_offset(id: &str) -> (u16, u16) {
    lock(&SCROLL).as_ref().and_then(|map| map.get(id).copied()).unwrap_or((0, 0))
}

/// Whether `id` has a stored scroll offset yet. Used to tell a freshly mounted
/// widget (no entry) apart from one deliberately scrolled to the top (`(0, 0)`).
pub(crate) fn has_scroll_offset(id: &str) -> bool {
    lock(&SCROLL).as_ref().is_some_and(|map| map.contains_key(id))
}

/// Store the scroll offset for `id`.
pub(crate) fn set_scroll_offset(id: &str, offset: (u16, u16)) {
    lock(&SCROLL).get_or_insert_with(std::collections::HashMap::new).insert(id.to_owned(), offset);
}

/// Persistent per-component-state slots ("hooks"), keyed by call order.
static HOOKS: Mutex<Vec<Box<dyn Any + Send + Sync>>> = Mutex::new(Vec::new());
/// Index into `HOOKS` during the current render.
static HOOK_INDEX: Mutex<usize> = Mutex::new(0);
/// Whether a render is running (so `signal` knows to persist via `HOOKS`).
static IN_RENDER: AtomicBool = AtomicBool::new(false);

/// Minimum time between rendered frames (~60 FPS cap).
const FRAME: Duration = Duration::from_millis(16);

/// Return the persisted signal for the current call position, or create and
/// store it on first render. Outside a render, just create a fresh one.
pub(crate) fn hook_signal<T, F>(create: F) -> Signal<T>
where
    T: Send + Sync + 'static,
    F: FnOnce() -> Signal<T>,
{
    if !IN_RENDER.load(Ordering::Relaxed) {
        return create();
    }
    let mut hooks = lock(&HOOKS);
    let index = {
        let mut i = lock(&HOOK_INDEX);
        let current = *i;
        *i += 1;
        current
    };
    if let Some(slot) = hooks.get(index)
        && let Some(existing) = slot.downcast_ref::<Signal<T>>()
    {
        return *existing;
    }
    let signal = create();
    if index == hooks.len() {
        hooks.push(Box::new(signal));
    }
    signal
}

/// Lock without panicking, recovering from poisoning.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Start the render thread with a frame of the given size. Called by the guard.
pub(crate) fn start(cols: u16, rows: u16) {
    *lock(&STATE) = Some(State {
        front: Buffer::new(cols, rows),
        back: Buffer::new(cols, rows),
        out: String::new(),
    });
    *lock(&INTERACTION) =
        Some(Interaction { hits: Vec::new(), focused: None, focus_visible: false, hovered: None, pressed: None });
    *lock(&CLOCK) = Some(Instant::now());
    {
        let mut wake = lock(&WAKE);
        wake.running = true;
        wake.dirty = true;
    }
    *lock(&THREAD) = Some(thread::spawn(render_loop));
    *lock(&WATCH_THREAD) = Some(thread::spawn(watch_loop));
}

/// The resize watcher: polls the terminal size and requests a render whenever it
/// differs from the current frame, so a resize repaints even when nothing else is
/// dirty and nothing is animating (the render loop is otherwise idle then). Sole
/// job is to `notify`; the render thread does the actual refit. Exits on stop.
fn watch_loop() {
    loop {
        if !lock(&WAKE).running {
            break;
        }
        if let Ok(current) = raw::size()
            && (current.cols, current.rows) != size()
        {
            notify();
        }
        thread::sleep(WATCH_INTERVAL);
    }
}

/// Stop the render thread, join it, and drop all engine state. Called by the
/// guard on drop (before the terminal is restored).
pub(crate) fn stop() {
    {
        let mut wake = lock(&WAKE);
        wake.running = false;
    }
    WAKE_CV.notify_one();
    if let Some(handle) = lock(&THREAD).take() {
        let _ = handle.join();
    }
    if let Some(handle) = lock(&WATCH_THREAD).take() {
        let _ = handle.join();
    }
    *lock(&STATE) = None;
    *lock(&VIEW) = None;
    *lock(&INTERACTION) = None;
    lock(&HOOKS).clear();
    *lock(&HOOK_INDEX) = 0;
    *lock(&SCROLL) = None;
    *lock(&IMAGE) = None;
    super::image_cache::clear();
    *lock(&SCROLL_DRAG) = None;
    *lock(&TAB_DRAG) = None;
    *lock(&TAB_ACTIVE) = None;
    *lock(&SELECTION) = None;
    COPY_PENDING.store(false, Ordering::Relaxed);
    lock(&ANIM).clear();
    *lock(&COLOR_ANIM) = None;
    *lock(&CLOCK) = None;
    ANIMATING.store(false, Ordering::Relaxed);
}

/// Request a re-render (non-blocking). Coalesced and FPS-capped by the render
/// thread, so calling it rapidly never renders above the max frame rate. Useful
/// to drive external animations (mutate your own state, then `rerender`).
pub fn rerender() {
    notify();
}

/// Mark the UI dirty and wake the render thread. Non-blocking.
pub(crate) fn notify() {
    {
        let mut wake = lock(&WAKE);
        wake.dirty = true;
    }
    WAKE_CV.notify_one();
}

/// The render thread: render whenever dirty, sleep while idle, exit on stop.
///
/// Renders are capped at one per [`FRAME`]: a burst of `notify`s coalesces into
/// a single frame, so no amount of `rerender`/`set` can exceed the max FPS.
fn render_loop() {
    let mut last_render: Option<Instant> = None;
    loop {
        {
            let mut wake = lock(&WAKE);
            // Block until dirty; but while animating/marquee, wake each FRAME to
            // tick the clock even without a change.
            loop {
                if !wake.running || wake.dirty {
                    break;
                }
                if ticking() {
                    wake = match WAKE_CV.wait_timeout(wake, FRAME) {
                        Ok((guard, _)) => guard,
                        Err(poisoned) => poisoned.into_inner().0,
                    };
                    break;
                }
                wake = match WAKE_CV.wait(wake) {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
            }
            if !wake.running {
                break;
            }
        }
        // FPS cap: wait out the rest of the frame; changes during the wait
        // coalesce into the render below.
        if let Some(last) = last_render {
            let elapsed = last.elapsed();
            if elapsed < FRAME {
                thread::sleep(FRAME.saturating_sub(elapsed));
            }
        }
        // Clear dirty just before rendering so coalesced changes are captured.
        lock(&WAKE).dirty = false;
        last_render = Some(Instant::now());
        advance_animations();
        let _ = render();
    }
}

/// The current frame size, or `(0, 0)` if no session is active.
pub(crate) fn size() -> (u16, u16) {
    lock(&STATE)
        .as_ref()
        .map_or((0, 0), |state| (state.front.width(), state.front.height()))
}

/// Set the root view (a component returning the UI tree) and request a render.
pub fn set_frame(view: impl Fn() -> Ui + Send + 'static) {
    *lock(&VIEW) = Some(Box::new(view));
    notify();
}

/// Resize the buffers to `(cols, rows)`, clearing the screen on a size change.
fn fit(state: &mut State, cols: u16, rows: u16) -> io::Result<()> {
    if state.back.width() != cols || state.back.height() != rows {
        state.back.resize(cols, rows);
    }
    if state.front.width() != cols || state.front.height() != rows {
        state.front.resize(cols, rows);
        raw::write(b"\x1b[2J")?;
    }
    Ok(())
}

/// Run the view, lay it out, write the diff, and record interactive elements.
/// Called only on the render thread.
fn render() -> io::Result<()> {
    let mut state_guard = lock(&STATE);
    let Some(state) = state_guard.as_mut() else {
        return Ok(());
    };
    let view_guard = lock(&VIEW);
    let Some(view) = view_guard.as_ref() else {
        return Ok(());
    };

    let (cols, rows) = raw::size().map_or_else(
        |_| (state.front.width(), state.front.height()),
        |size| (size.cols, size.rows),
    );
    fit(state, cols, rows)?;

    let (focused, focus_visible, hovered) = {
        let guard = lock(&INTERACTION);
        (
            guard.as_ref().and_then(|i| i.focused),
            guard.as_ref().is_some_and(|i| i.focus_visible),
            guard.as_ref().and_then(|i| i.hovered),
        )
    };

    // Reset hook index so component-local signals map to their persisted slots.
    *lock(&HOOK_INDEX) = 0;
    // Cleared here; layout sets it again if a marquee is drawn this frame.
    ANIMATING.store(false, Ordering::Relaxed);
    IN_RENDER.store(true, Ordering::Relaxed);
    let ui = view();
    IN_RENDER.store(false, Ordering::Relaxed);

    state.back.clear();
    let mut layout = Layout {
        hits: Vec::new(),
        focused_index: focused,
        focus_visible,
        next_focusable: 0,
        hovered_index: hovered,
        deferred: Vec::new(),
        screen: Rect { x: 0, y: 0, width: cols, height: rows },
    };
    let area = Rect { x: 0, y: 0, width: cols, height: rows };
    layout::render(&ui, area, &mut state.back, &mut layout, None, true);
    layout::flush_overlays(&mut state.back, &mut layout);
    draw_hover_tooltip(&mut state.back, &layout.hits, hovered, (cols, rows));
    apply_selection_overlay(&mut state.back, &layout.hits);
    render::render(&mut state.front, &state.back, &mut state.out);
    raw::write(state.out.as_bytes())?;

    dedup_ids(&mut layout.hits);
    if let Some(interaction) = lock(&INTERACTION).as_mut() {
        interaction.hits = layout.hits;
        apply_autofocus(interaction);
    }
    Ok(())
}

/// Restart the tooltip rest-timer for a new hover target; if it has a title, wake
/// the renderer once after the delay so the tooltip appears (only if still hovered).
fn begin_hover_timer(hits: &[Hit], target: Option<usize>) {
    *lock(&HOVER_SINCE) = Some(Instant::now());
    if target.and_then(|i| hits.get(i)).is_some_and(|h| h.title.is_some()) {
        std::thread::spawn(|| {
            std::thread::sleep(TOOLTIP_DELAY);
            notify();
        });
    }
}

/// Paint the hovered element's title tooltip, once the mouse has rested on it for
/// [`TOOLTIP_DELAY`]. Drawn last (over everything) and clamped on screen.
fn draw_hover_tooltip(buffer: &mut Buffer, hits: &[Hit], hovered: Option<usize>, screen: (u16, u16)) {
    let Some(hit) = hovered.and_then(|i| hits.get(i)) else {
        return;
    };
    let Some(title) = hit.title.as_deref() else {
        return;
    };
    if (*lock(&HOVER_SINCE)).is_none_or(|since| since.elapsed() < TOOLTIP_DELAY) {
        return;
    }
    layout::draw_tooltip(buffer, hit.bounds, title, screen, TOOLTIP_FG, TOOLTIP_BG);
}

/// Focus any `autofocus` element that just appeared, so a freshly shown
/// input/overlay grabs focus with no imperative timing dance. Fires once per
/// appearance; like mouse/programmatic focus it is not shown visually (no ring).
///
/// An element's identity for "did it just appear" is internal - no user `id`
/// required: its user id when it has one (stable across reordering), otherwise its
/// position in the focus order. Only focusable elements can autofocus.
fn apply_autofocus(interaction: &mut Interaction) {
    let mut seen = lock(&AUTOFOCUS_SEEN).take().unwrap_or_default();
    let mut now = std::collections::HashSet::new();
    let mut appeared: Option<usize> = None;
    for hit in &interaction.hits {
        if !hit.autofocus {
            continue;
        }
        let Some(focus_index) = hit.focus_index else {
            continue; // autofocus only applies to focusable elements
        };
        let key = hit.id.clone().unwrap_or_else(|| format!("\u{1}af:{focus_index}"));
        if !seen.contains(&key) {
            appeared = Some(focus_index);
        }
        now.insert(key);
    }
    if let Some(focus_index) = appeared {
        interaction.focused = Some(focus_index);
        interaction.focus_visible = false;
    }
    seen.clear();
    seen.extend(now);
    *lock(&AUTOFOCUS_SEEN) = Some(seen);
}

/// Enforce unique ids: a duplicate id is dropped so an id refers to exactly one
/// element (the first that used it). Groups stay shared.
fn dedup_ids(hits: &mut [Hit]) {
    let mut seen = std::collections::HashSet::new();
    for hit in hits {
        if let Some(id) = hit.id.clone()
            && !seen.insert(id)
        {
            hit.id = None;
        }
    }
}

/// Move keyboard focus to the focusable element tagged with `id` (no-op if there
/// is no such focusable element), and request a render.
/// Give keyboard focus to the element tagged `id` (crate-internal: widgets like
/// the dropdown/tree drive their own focus). Public callers go through
/// [`find`](crate::console::find) + [`Element::focus`](crate::console::Element).
pub(crate) fn focus(id: &str) {
    if let Some(index) = find_id(id) {
        focus_hit(index);
    }
}

/// Hit-list index of the element tagged with `id`, if present.
pub(crate) fn find_id(id: &str) -> Option<usize> {
    lock(&INTERACTION)
        .as_ref()?
        .hits
        .iter()
        .position(|hit| hit.id.as_deref() == Some(id))
}

/// Hit-list indices of every element in `group`, in tree order.
pub(crate) fn find_group(group: &str) -> Vec<usize> {
    lock(&INTERACTION).as_ref().map_or_else(Vec::new, |interaction| {
        interaction
            .hits
            .iter()
            .enumerate()
            .filter(|(_, hit)| hit.groups.iter().any(|g| g == group))
            .map(|(index, _)| index)
            .collect()
    })
}

/// The screen bounds of the hit at `index`, if it exists.
pub(crate) fn hit_bounds(index: usize) -> Option<Rect> {
    lock(&INTERACTION).as_ref()?.hits.get(index).map(|hit| hit.bounds)
}

/// The opaque `data` metadata of the hit at `index` (from the last render).
pub(crate) fn hit_data(index: usize) -> Option<String> {
    lock(&INTERACTION).as_ref()?.hits.get(index)?.data.clone()
}

/// The `id` of the hit at `index`, if it has one.
pub(crate) fn hit_id(index: usize) -> Option<String> {
    lock(&INTERACTION).as_ref()?.hits.get(index)?.id.clone()
}

/// The groups of the hit at `index`.
pub(crate) fn hit_groups(index: usize) -> Vec<String> {
    lock(&INTERACTION)
        .as_ref()
        .and_then(|i| i.hits.get(index))
        .map(|hit| hit.groups.clone())
        .unwrap_or_default()
}

/// The content size `(width, height)` of the hit at `index` (the interactive area,
/// box insets removed).
pub(crate) fn hit_size(index: usize) -> Option<(u16, u16)> {
    lock(&INTERACTION).as_ref()?.hits.get(index).map(|hit| hit.content_size)
}

/// The current scroll offset `(x, y)` of the scroll panel at `index`, or `None` if
/// it is not a scroll panel.
pub(crate) fn scroll_of(index: usize) -> Option<(u16, u16)> {
    let guard = lock(&INTERACTION);
    let target = guard.as_ref()?.hits.get(index)?.scroll.as_ref()?;
    Some(scroll_offset(&target.id))
}

/// The maximum scroll offset `(x, y)` of the scroll panel at `index` (how far it can
/// scroll; it is at the end on an axis when its offset equals this), or `None` if it
/// is not a scroll panel.
pub(crate) fn scroll_max_of(index: usize) -> Option<(u16, u16)> {
    let guard = lock(&INTERACTION);
    Some(guard.as_ref()?.hits.get(index)?.scroll.as_ref()?.max)
}

/// How the hit at `index` participates in keyboard focus.
pub(crate) fn hit_focusable(index: usize) -> Focusable {
    let guard = lock(&INTERACTION);
    let Some(hit) = guard.as_ref().and_then(|i| i.hits.get(index)) else {
        return Focusable::No;
    };
    if hit.focus_index.is_none() {
        Focusable::No
    } else if hit.tab_stop {
        Focusable::Tab
    } else {
        Focusable::NoTab
    }
}

/// Whether the hit at `index` is the focused element.
pub(crate) fn is_focused(index: usize) -> bool {
    let guard = lock(&INTERACTION);
    let Some(interaction) = guard.as_ref() else {
        return false;
    };
    interaction
        .hits
        .get(index)
        .and_then(|hit| hit.focus_index)
        .is_some_and(|focus| interaction.focused == Some(focus))
}

/// Whether the last mouse position is inside the hit at `index`.
pub(crate) fn is_hovered(index: usize) -> bool {
    let (px, py) = last_mouse();
    lock(&INTERACTION).as_ref().and_then(|i| i.hits.get(index)).is_some_and(|hit| {
        let b = hit.bounds;
        px >= b.x
            && px < b.x.saturating_add(b.width)
            && py >= b.y
            && py < b.y.saturating_add(b.height)
    })
}

/// The hit-list index of the parent of the hit at `index` (for `Element::parent`).
pub(crate) fn hit_parent(index: usize) -> Option<usize> {
    lock(&INTERACTION).as_ref()?.hits.get(index)?.parent
}

/// The hit-list indices whose parent is `index`, in order (for `Element::children`).
pub(crate) fn hit_children(index: usize) -> Vec<usize> {
    lock(&INTERACTION).as_ref().map_or_else(Vec::new, |interaction| {
        interaction
            .hits
            .iter()
            .enumerate()
            .filter(|(_, hit)| hit.parent == Some(index))
            .map(|(i, _)| i)
            .collect()
    })
}

/// Scroll the enclosing scroll panel of the hit at `index` so it is in view.
pub(crate) fn scroll_into_view(index: usize) {
    let plan = {
        let guard = lock(&INTERACTION);
        let Some(interaction) = guard.as_ref() else {
            return;
        };
        let Some((id, rect)) = interaction.hits.get(index).and_then(|hit| hit.in_scroll.clone())
        else {
            return;
        };
        let Some(target) =
            interaction.hits.iter().find_map(|h| h.scroll.as_ref().filter(|t| t.id == id))
        else {
            return;
        };
        let (off_x, off_y) = scroll_offset(&id);
        let new_x = bring_into_view(off_x, rect.x, rect.width, target.view.0, target.max.0);
        let new_y = bring_into_view(off_y, rect.y, rect.height, target.view.1, target.max.1);
        (id, new_x, new_y)
    };
    set_scroll_offset(&plan.0, (plan.1, plan.2));
    notify();
}

/// Move keyboard focus to the next / previous tab stop (like Tab / Shift+Tab).
pub fn focus_next() {
    dispatch_key(KeyPress::new(Key::Tab));
}

/// Move keyboard focus to the previous tab stop.
pub fn focus_prev() {
    dispatch_key(KeyPress { key: Key::Tab, ctrl: false, alt: false, shift: true });
}

/// Copy arbitrary `text` to the system clipboard (OSC 52), independent of any text
/// selection.
pub fn set_clipboard(text: &str) {
    super::clipboard::copy(text);
}

/// Run `callback` once after `delay`, then request a re-render. Non-blocking (runs
/// on its own thread); the callback can freely mutate signals.
pub fn after(delay: Duration, callback: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        callback();
        notify();
    });
}

/// Run `callback` every `period`, requesting a re-render after each tick, until the
/// returned [`Interval`] is cancelled. Non-blocking (runs on its own thread).
pub fn interval(period: Duration, callback: impl Fn() + Send + 'static) -> Interval {
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancelled);
    std::thread::spawn(move || {
        while !flag.load(Ordering::Relaxed) {
            std::thread::sleep(period);
            if flag.load(Ordering::Relaxed) {
                break;
            }
            callback();
            notify();
        }
    });
    Interval::new(cancelled)
}

/// Find the handler for `event`, starting at hit `start` and bubbling up the
/// parent chain: the first ancestor (including `start`) that has a handler for
/// `event` handles it; if none do, the event is unhandled.
fn bubble_handler(hits: &[Hit], start: usize, event: Event) -> Option<Handler> {
    let mut index = Some(start);
    while let Some(i) = index {
        let hit = hits.get(i)?;
        if let Some((_, handler)) = hit.handlers.iter().find(|(e, _)| *e == event) {
            return Some(handler.clone());
        }
        index = hit.parent;
    }
    None
}

/// Like [`bubble_handler`] but for a widget's intrinsic DEFAULT action.
fn bubble_default(hits: &[Hit], start: usize, event: Event) -> Option<Handler> {
    let mut index = Some(start);
    while let Some(i) = index {
        let hit = hits.get(i)?;
        if let Some((_, handler)) = hit.default_handlers.iter().find(|(e, _)| *e == event) {
            return Some(handler.clone());
        }
        index = hit.parent;
    }
    None
}

/// Whether anything in the bubble chain handles `event` (user or default).
fn chain_handles(hits: &[Hit], start: usize, event: Event) -> bool {
    bubble_handler(hits, start, event).is_some() || bubble_default(hits, start, event).is_some()
}

/// The user handlers in the bubble chain (target first, then ancestors), the
/// widget's default action, the args, and the shared `prevent_default` /
/// `stop_propagation` control.
struct Planned {
    user: Vec<Handler>,
    default: Option<Handler>,
    args: EventArgs,
    control: EventControl,
}

/// Every user handler for `event` on the parent chain, in bubble order: the hit
/// at `start` first, then each ancestor up to the root.
fn bubble_chain(hits: &[Hit], start: usize, event: Event) -> Vec<Handler> {
    let mut chain = Vec::new();
    let mut index = Some(start);
    while let Some(i) = index {
        let Some(hit) = hits.get(i) else {
            break;
        };
        if let Some((_, handler)) = hit.handlers.iter().find(|(e, _)| *e == event) {
            chain.push(handler.clone());
        }
        index = hit.parent;
    }
    chain
}

/// Resolve `event` at hit `start`: collect the bubbling user handlers and the
/// nearest default action; build the args (with a fresh control). `None` if
/// nothing handles it.
fn plan(
    hits: &[Hit],
    start: usize,
    event: Event,
    make_args: impl FnOnce(EventControl) -> EventArgs,
) -> Option<Planned> {
    let user = bubble_chain(hits, start, event);
    let default = bubble_default(hits, start, event);
    if user.is_empty() && default.is_none() {
        return None;
    }
    let control = EventControl::new();
    let args = make_args(control.clone());
    Some(Planned { user, default, args, control })
}

/// Run planned events: the user handlers bubble from the target up through its
/// ancestors, stopping early if one calls `stop_propagation`; then the widget's
/// default action runs unless a handler called `prevent_default`. Called after
/// the interaction lock is released.
fn run_all(planned: Vec<Planned>) {
    for entry in planned {
        for handler in entry.user {
            handler(entry.args.clone());
            if entry.control.is_stopped() {
                break;
            }
        }
        if !entry.control.is_prevented()
            && let Some(default) = entry.default
        {
            default(entry.args);
        }
    }
}

/// A controlled widget's new value, recorded by [`note_change`] while its default
/// action runs, so the engine can fire an [`Event::Change`] afterwards. Cleared each
/// time it is consumed (or at the start of the next key/mouse dispatch).
static PENDING_CHANGE: Mutex<Option<String>> = Mutex::new(None);

/// Called by a controlled widget (input/checkbox/radio/slider/dropdown) from its
/// default action when USER interaction changed its value. The engine turns this
/// into an [`Event::Change`] on that element after the triggering event finishes.
pub(crate) fn note_change(value: String) {
    *lock(&PENDING_CHANGE) = Some(value);
}

/// If a widget recorded a value change during the just-run event, fire `Event::Change`
/// on the hit at `target` (bubbling to ancestors). Runs after the triggering event's
/// handlers, so the change is already applied to the bound signal.
fn fire_pending_change(target: Option<usize>) {
    let Some(value) = lock(&PENDING_CHANGE).take() else {
        return;
    };
    let Some(index) = target else {
        return;
    };
    let planned = lock(&INTERACTION).as_ref().and_then(|interaction| {
        let hit = interaction.hits.get(index)?;
        let (id, groups) = (hit.id.clone(), hit.groups.clone());
        plan(&interaction.hits, index, Event::Change, move |control| {
            EventArgs::Change(ChangeArgs { id, groups, value, control })
        })
    });
    if let Some(planned) = planned {
        run_all(vec![planned]);
    }
}

/// The hit index of the currently focused element, if any (for firing `Event::Change`
/// from a keyboard edit, which targets the focused control).
fn focused_hit_index() -> Option<usize> {
    let guard = lock(&INTERACTION);
    let interaction = guard.as_ref()?;
    let focused = interaction.focused?;
    interaction.hits.iter().position(|hit| hit.focus_index == Some(focused))
}

/// Fire the click handler for the hit at `index` (bubbling to an ancestor if the
/// hit itself has none), then request a render. The click position is the
/// element's top-left cell; the args carry the clicked (target) element's id.
pub(crate) fn click_hit(index: usize) {
    let planned = lock(&INTERACTION).as_ref().and_then(|interaction| {
        let hit = interaction.hits.get(index)?;
        let id = hit.id.clone();
        let groups = hit.groups.clone();
        let position = Position { x: hit.bounds.x, y: hit.bounds.y };
        let size = (hit.bounds.width, hit.bounds.height);
        plan(&interaction.hits, index, Event::Click, move |control| {
            EventArgs::Click(ClickArgs {
                id,
                groups,
                position,
                local: Position { x: 0, y: 0 },
                size,
                button: MouseButton::Left,
                control,
            })
        })
    });
    if let Some(planned) = planned {
        run_all(vec![planned]);
    }
    notify();
}

/// Give keyboard focus to the hit at `index` (if focusable), then request a
/// render.
pub(crate) fn focus_hit(index: usize) {
    let focus_index = lock(&INTERACTION)
        .as_ref()
        .and_then(|interaction| interaction.hits.get(index))
        .and_then(|hit| hit.focus_index);
    if let Some(focus_index) = focus_index
        && let Some(interaction) = lock(&INTERACTION).as_mut()
    {
        interaction.focused = Some(focus_index);
        // Programmatic focus is not shown visually (like mouse focus); only
        // keyboard (Tab) focus draws the ring / focus colors.
        interaction.focus_visible = false;
    }
    ensure_focused_visible();
    notify();
}

/// How long a smooth programmatic scroll takes.
const SMOOTH_SCROLL: Duration = Duration::from_millis(180);

/// Scroll the panel at hit `index` to offset `(x, y)`, clamped to its bounds,
/// jumping (`Instant`) or easing (`Smooth`). Returns `None` if the hit is missing
/// or is not a scroll panel. Requests a render on success.
pub(crate) fn scroll_element(
    index: usize,
    x: u16,
    y: u16,
    behavior: ScrollBehavior,
) -> Option<()> {
    let (id, from, to) = {
        let guard = lock(&INTERACTION);
        let target = guard.as_ref()?.hits.get(index)?.scroll.as_ref()?;
        let to = (x.min(target.max.0), y.min(target.max.1));
        (target.id.clone(), scroll_offset(&target.id), to)
    };
    if behavior == ScrollBehavior::Instant {
        set_scroll_offset(&id, to);
        notify();
        return Some(());
    }
    // Smooth: ease the offset from `from` to `to` over the render clock. The
    // interpolation is integer (permille) to avoid lossy float->int casts: the
    // driving `Anim` just keeps frames ticking for the duration, and each frame
    // recomputes the offset from elapsed time with an EaseOut curve.
    let start = Instant::now();
    let dur = SMOOTH_SCROLL.as_millis().max(1);
    let (fx, fy) = (i64::from(from.0), i64::from(from.1));
    let (dx, dy) = (i64::from(to.0) - fx, i64::from(to.1) - fy);
    start_animation(SMOOTH_SCROLL, move || {
        let elapsed = start.elapsed().as_millis().min(dur);
        let t = i64::try_from(elapsed.saturating_mul(1000) / dur).unwrap_or(1000);
        let eased = t * (2000 - t) / 1000; // EaseOut `t*(2-t)` in permille (0..1000)
        let clamp = |base: i64, delta: i64| {
            u16::try_from((base + delta * eased / 1000).clamp(0, i64::from(u16::MAX))).unwrap_or(0)
        };
        set_scroll_offset(&id, (clamp(fx, dx), clamp(fy, dy)));
    });
    Some(())
}

/// Register an internal animation on the render clock that calls `set` each frame for
/// `duration` (like [`animate`], but the setter is a raw closure that manages its
/// own interpolation rather than a signal). Used for smooth scrolling.
fn start_animation(duration: Duration, set: impl Fn() + Send + 'static) {
    let id = {
        let mut next = lock(&ANIM_ID);
        *next = next.saturating_add(1);
        *next
    };
    lock(&ANIM).push(Anim {
        id,
        start: Instant::now(),
        duration,
        from: 0.0,
        to: 1.0,
        easing: Easing::Linear,
        set: Box::new(move |_| set()),
    });
    notify();
}

/// If the focused element lives inside a scroll panel and is outside the viewport,
/// adjust the panel's scroll offset to bring it into view (scroll-to-focused).
pub(crate) fn ensure_focused_visible() {
    let plan = {
        let guard = lock(&INTERACTION);
        let Some(interaction) = guard.as_ref() else {
            return;
        };
        let Some(focused) = interaction.focused else {
            return;
        };
        let Some(hit) = interaction.hits.iter().find(|h| h.focus_index == Some(focused)) else {
            return;
        };
        let Some((id, rect)) = hit.in_scroll.clone() else {
            return;
        };
        let Some(target) = interaction.hits.iter().find_map(|h| h.scroll.as_ref().filter(|t| t.id == id))
        else {
            return;
        };
        let (off_x, off_y) = scroll_offset(&id);
        let new_x = bring_into_view(off_x, rect.x, rect.width, target.view.0, target.max.0);
        let new_y = bring_into_view(off_y, rect.y, rect.height, target.view.1, target.max.1);
        (id, new_x, new_y)
    };
    set_scroll_offset(&plan.0, (plan.1, plan.2));
}

/// The scroll offset that brings the content-space span `[start, start+size)` into
/// a `view`-sized window currently at `offset`, clamped to `[0, max]`.
fn bring_into_view(offset: u16, start: u16, size: u16, view: u16, max: u16) -> u16 {
    let end = start.saturating_add(size);
    let adjusted = if start < offset {
        start
    } else if end > offset.saturating_add(view) {
        end.saturating_sub(view)
    } else {
        offset
    };
    adjusted.min(max)
}

/// The event a key maps to: Enter/Space activate (`Click`), else a `Key` event.
fn event_for_key(key: Key) -> Event {
    match key {
        Key::Enter | Key::Char(' ') => Event::Click,
        _ => Event::Key,
    }
}

/// Route a key press: Tab moves focus, other keys activate the focused element.
///
/// Non-blocking: mutates focus / fires a handler and wakes the render thread.
/// The frontmost hit not hidden behind a backdrop, falling back to the root. Used
/// to target a key when nothing is focused, so the topmost overlay handles it first
/// (and can `stop_propagation`), while a root handler still catches what bubbles up.
fn frontmost_unoccluded(hits: &[Hit]) -> Option<usize> {
    hits.iter()
        .enumerate()
        .rev()
        .find(|&(index, _)| !occluded_by_backdrop(hits, index))
        .map(|(index, _)| index)
        .or_else(|| hits.iter().position(|hit| hit.parent.is_none()))
}

/// The focus position Tab / Shift+Tab moves to: the next (or previous, when `shift`)
/// TAB STOP after `current`, walking `focusable` in order and wrapping. Tab stops
/// skip `.no_tab()` elements and any hidden behind a backdrop. `None` if there are no
/// eligible stops.
fn next_tab_stop(hits: &[Hit], focusable: &[usize], current: Option<usize>, shift: bool) -> Option<usize> {
    let stops: Vec<usize> = focusable
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, h)| hits.get(*h).is_some_and(|hit| hit.tab_stop) && !occluded_by_backdrop(hits, *h))
        .map(|(pos, _)| pos)
        .collect();
    if stops.is_empty() {
        return None;
    }
    match current {
        Some(cur) if shift => {
            stops.iter().rev().copied().find(|&s| s < cur).or_else(|| stops.last().copied())
        }
        Some(cur) => stops.iter().copied().find(|&s| s > cur).or_else(|| stops.first().copied()),
        None if shift => stops.last().copied(),
        None => stops.first().copied(),
    }
}

pub fn dispatch_key(press: KeyPress) {
    let planned = {
        let mut guard = lock(&INTERACTION);
        let Some(interaction) = guard.as_mut() else {
            return;
        };

        // Focusable elements (form controls / `.focusable()`), in focus order.
        let focusable: Vec<usize> = interaction
            .hits
            .iter()
            .enumerate()
            .filter(|(_, hit)| hit.focus_index.is_some())
            .map(|(index, _)| index)
            .collect();

        let count = focusable.len();
        let current = interaction.focused.filter(|&i| i < count);
        if press.key == Key::Tab && !focusable.is_empty() {
            if let Some(next) = next_tab_stop(&interaction.hits, &focusable, current, press.shift) {
                interaction.focused = Some(next);
                interaction.focus_visible = true; // keyboard focus is shown visually
            }
            None
        } else {
            // Deliver the key. With a focused control, it targets that control.
            // With NOTHING focused, it targets the FRONTMOST element that is not
            // hidden behind a backdrop and bubbles up from there - so an overlay
            // can handle its own keys (and `stop_propagation` to keep them off the
            // root) without needing focus, while a global handler on the root still
            // fires when nothing closer handles the key. A key never auto-focuses
            // the first control; only Tab moves focus.
            let no_focus = current.is_none();
            let hit_index = match current {
                Some(active) => {
                    interaction.focused = Some(active);
                    focusable.get(active).copied()
                }
                None => frontmost_unoccluded(&interaction.hits),
            };
            hit_index.and_then(|hit_index| {
                // A key must not reach a FOCUSED element hidden under a backdrop.
                // (The no-focus target is chosen non-occluded above, so it is exempt.)
                if !no_focus && occluded_by_backdrop(&interaction.hits, hit_index) {
                    return None;
                }
                let hit = interaction.hits.get(hit_index)?;
                // A focused scroll panel consumes the scroll keys (arrows, Page,
                // Home/End) to move its viewport instead of activating.
                if !no_focus
                    && let Some(target) = &hit.scroll
                    && let Some(offset) = key_scroll(press.key, target).filter(|_| target.keys)
                {
                    set_scroll_offset(&target.id, offset);
                    return None;
                }
                // Enter/Space normally activate the FOCUSED control (Click). Without
                // focus there is nothing to activate, so deliver it as a plain Key
                // event instead (handlers along the bubble chain still see it) - it
                // never clicks whatever element happens to be frontmost. A focused
                // element that takes keys but has no Click action (e.g. a text input)
                // also gets the raw key so Space/Enter reach it as text.
                let mut event = event_for_key(press.key);
                if event == Event::Click
                    && (no_focus
                        || (!chain_handles(&interaction.hits, hit_index, Event::Click)
                            && chain_handles(&interaction.hits, hit_index, Event::Key)))
                {
                    event = Event::Key;
                }
                let id = hit.id.clone();
                let groups = hit.groups.clone();
                let size = hit.content_size;
                let bounds = hit.bounds;
                plan(&interaction.hits, hit_index, event, move |control| {
                    if event == Event::Click {
                        EventArgs::Click(ClickArgs {
                            id,
                            groups,
                            position: Position { x: bounds.x, y: bounds.y },
                            local: Position { x: 0, y: 0 },
                            size: (bounds.width, bounds.height),
                            button: MouseButton::Left,
                            control,
                        })
                    } else {
                        EventArgs::Key(KeyArgs { id, groups, press, size, control })
                    }
                })
            })
        }
    };

    if let Some(planned) = planned {
        run_all(vec![planned]);
    }
    fire_pending_change(focused_hit_index()); // Change targets the focused control.
    // A key press may have moved focus (Tab, or a widget's own nav); keep the
    // focused element in view if it lives in a scroll panel.
    ensure_focused_visible();
    notify();
}

/// Whether the focusable hit at `index` is FULLY covered by a backdrop painted
/// above it (a later hit). A backdrop lies over the content in its area, so it
/// must absorb keyboard focus (as it already absorbs clicks/hover) to anything
/// wholly beneath it. Partially covered elements stay focusable (still visible).
fn occluded_by_backdrop(hits: &[Hit], index: usize) -> bool {
    let Some(target) = hits.get(index) else {
        return false;
    };
    let inner = target.bounds;
    if inner.width == 0 || inner.height == 0 {
        return false;
    }
    hits.iter().skip(index.saturating_add(1)).any(|h| h.backdrop && rect_contains(h.bounds, inner))
}

/// Whether `outer` fully contains `inner` (both as half-open cell rects).
fn rect_contains(outer: Rect, inner: Rect) -> bool {
    let (ox, oy) = (u32::from(outer.x), u32::from(outer.y));
    let (ix, iy) = (u32::from(inner.x), u32::from(inner.y));
    ox <= ix
        && oy <= iy
        && ox + u32::from(outer.width) >= ix + u32::from(inner.width)
        && oy + u32::from(outer.height) >= iy + u32::from(inner.height)
}

/// The topmost hit containing the cell `(x, y)`, or `None`. Later hits (children,
/// overlays) are on top, so the search runs back to front.
fn topmost_hit(hits: &[Hit], x: u16, y: u16) -> Option<usize> {
    hits
        .iter()
        .enumerate()
        .rev()
        .find(|(_, hit)| {
            let b = hit.bounds;
            x >= b.x
                && x < b.x.saturating_add(b.width)
                && y >= b.y
                && y < b.y.saturating_add(b.height)
        })
        .map(|(index, _)| index)
}

/// Route a mouse event: hit-test the topmost element under the mouse and fire
/// the matching handler (bubbling to an ancestor if needed), then its default
/// action unless a handler called `prevent_default`. A press+release on the same
/// element also fires `Click`; motion fires `Hover` when the topmost element
/// changes. Non-blocking.
pub fn dispatch_mouse(mouse: MouseInput) {
    LAST_MOUSE.store((u32::from(mouse.x) << 16) | u32::from(mouse.y), Ordering::Relaxed);
    let planned = {
        let mut guard = lock(&INTERACTION);
        let Some(interaction) = guard.as_mut() else {
            return;
        };
        let target = topmost_hit(&interaction.hits, mouse.x, mouse.y);
        let position = Position { x: mouse.x, y: mouse.y };
        let (id, groups, local, size) = target_context(&interaction.hits, target, position);
        let ctx = MouseCtx { id, groups, position, local, size, button: mouse.button };
        (plan_mouse(interaction, mouse.action, target, ctx), target)
    };
    let (planned, target) = planned;
    run_all(planned);
    // A click that toggled/selected a controlled widget under the cursor fires Change.
    fire_pending_change(target);
    // Copy a just-finished selection now that the interaction lock is released
    // (copy_selection re-locks STATE then INTERACTION, matching render's order).
    if COPY_PENDING.swap(false, Ordering::Relaxed) {
        copy_selection();
    }
    notify();
}

/// Copy the current text selection to the clipboard (OSC 52). The framework calls
/// this automatically when a selection drag ends; expose it so a key binding can
/// trigger it too. No-op if there is no non-empty selection.
pub fn copy_selection() {
    if let Some(text) = selection_text() {
        super::clipboard::copy(&text);
    }
}

/// The current text selection as a string, or `None` if nothing (non-empty) is
/// selected. Reads the same cells `copy_selection` would copy.
#[must_use]
pub fn selection_text() -> Option<String> {
    let state_guard = lock(&STATE);
    let state = state_guard.as_ref()?;
    let interaction = lock(&INTERACTION);
    let interaction = interaction.as_ref()?;
    let (start, end) = selection_span(lock(&SELECTION).clone())?;
    let text = gather_selection_text(&state.front, &interaction.hits, start, end);
    (!text.is_empty()).then_some(text)
}

/// Collect the selected text from the front buffer: only cells that are both
/// inside the selection range and within a selectable element, row by row (with
/// trailing blanks trimmed), rows joined by newlines.
fn gather_selection_text(
    buffer: &Buffer,
    hits: &[Hit],
    start: (u16, u16),
    end: (u16, u16),
) -> String {
    let width = buffer.width();
    let mut out = String::new();
    let mut y = start.1;
    while y <= end.1 {
        let mut row = String::new();
        let mut x = 0;
        while x < width {
            if in_selection(start, end, x, y)
                && over_selectable(hits, x, y)
                && let Some(cell) = buffer.get(x, y)
                && cell.ch != '\0'
            {
                // Skip '\0' cells: they are the second half of a wide character.
                row.push(cell.ch);
            }
            x = x.saturating_add(1);
        }
        out.push_str(row.trim_end());
        if y < end.1 {
            out.push('\n');
        }
        y = y.saturating_add(1);
    }
    out
}

/// The mouse context for a mouse event (target-relative details + button).
struct MouseCtx {
    id: Option<String>,
    groups: Vec<String>,
    position: Position,
    local: Position,
    size: (u16, u16),
    button: MouseButton,
}

/// Plan the handlers a mouse action fires, mutating focus/press/hover/scroll.
/// On a mouse press over hit `index`: start a scrollbar or image-pan drag (returns
/// `true`, swallowing the press), arm a tab-reorder gesture (returns `false`, the
/// press still fires normally), or nothing.
fn start_mouse_drag(interaction: &mut Interaction, index: usize, x: u16, y: u16) -> bool {
    let Some(hit) = interaction.hits.get(index) else {
        return false;
    };
    if let Some(drag) = scrollbar_drag(hit, x, y) {
        apply_drag(&drag, if drag.axis_y { y } else { x });
        *lock(&SCROLL_DRAG) = Some(drag);
        return true;
    }
    if let Some(img) = &hit.image
        && img.mouse
    {
        *lock(&IMAGE_DRAG) =
            Some(ImageDrag { id: img.id.clone(), start_pan: image_view(&img.id).1, start: (x, y) });
        return true;
    }
    if let Some(tab) = hit.tab
        && tab.region == TabRegion::Tab
        && tab.draggable
    {
        *lock(&TAB_DRAG) = Some((tab.index, false));
    }
    false
}

/// While a tab is being dragged, moving over a DIFFERENT tab reorders it live so
/// the dragged tab follows the cursor. Returns the `TabReorder` to fire and
/// advances the drag's current index.
fn tab_drag_move(hits: &[Hit], target: Option<usize>) -> Option<Planned> {
    let (from, _) = (*lock(&TAB_DRAG))?;
    let idx = target?;
    let tab = hits.get(idx).and_then(|h| h.tab)?;
    if tab.region != TabRegion::Tab || tab.index == from {
        return None;
    }
    let to = tab.index;
    *lock(&TAB_DRAG) = Some((to, true));
    plan(hits, idx, Event::TabReorder, move |control| {
        EventArgs::Tab(TabArgs { id: None, groups: Vec::new(), index: from, to: Some(to), control })
    })
}

/// Build the tab event for a clean click on a tab-strip region (select / close /
/// add), bubbling to the panel.
fn tab_click_up(hits: &[Hit], index: usize, id: Option<String>, groups: Vec<String>) -> Option<Planned> {
    let tab = hits.get(index).and_then(|h| h.tab)?;
    let event = match tab.region {
        TabRegion::Tab => Event::TabSelect,
        TabRegion::Close => Event::TabClose,
        TabRegion::Add => Event::TabAdd,
    };
    let tab_index = tab.index;
    plan(hits, index, event, move |control| {
        EventArgs::Tab(TabArgs { id, groups, index: tab_index, to: None, control })
    })
}

fn plan_mouse(
    interaction: &mut Interaction,
    action: MouseAction,
    target: Option<usize>,
    p: MouseCtx,
) -> Vec<Planned> {
    let MouseCtx { id, groups, position, local, size, button } = p;
    let mut planned = Vec::new();
    match action {
        MouseAction::Down => {
            interaction.pressed = target;
            if let Some(index) = target {
                // Focus is set on a CLEAN CLICK (release on the same element), not on
                // press. Pressing a scrollbar / pannable image starts a drag that
                // swallows the press; a draggable tab arms a reorder (but still fires
                // its normal handlers).
                if start_mouse_drag(interaction, index, position.x, position.y) {
                    return planned;
                }
                planned.extend(plan(&interaction.hits, index, Event::MouseDown, move |control| {
                    EventArgs::MouseDown(MouseDownArgs { id, groups, position, local, size, button, control })
                }));
            }
            // Only a LEFT press starts or clears a text selection: a fresh one
            // when over selectable text, otherwise clearing any previous. Right /
            // middle presses leave the selection intact, so a right-click can open
            // a context menu ("Copy") on already-selected text. (Placed after the
            // closures above consumed `id`/`groups`, so nothing borrows them here.)
            if button == MouseButton::Left {
                *lock(&SELECTION) = begin_selection(&interaction.hits, target, position);
            }
        }
        MouseAction::Up => {
            // A text-selection drag that actually moved: copy it and swallow the
            // release (no stray click on the selected text).
            {
                let mut guard = lock(&SELECTION);
                if let Some(sel) = guard.as_mut()
                    && sel.dragging
                {
                    sel.dragging = false;
                    if sel.anchor != sel.head {
                        interaction.pressed = None;
                        COPY_PENDING.store(true, Ordering::Relaxed);
                        return planned;
                    }
                    // Zero-length: it was a plain click, drop the selection and let
                    // normal click handling proceed below.
                    *guard = None;
                }
            }
            // Releasing ends any image pan or scrollbar drag (and swallows it).
            if lock(&IMAGE_DRAG).take().is_some() {
                interaction.pressed = None;
                return planned;
            }
            if lock(&SCROLL_DRAG).take().is_some() {
                interaction.pressed = None;
                return planned;
            }
            // End a tab drag: if it actually moved (reordered live during the
            // drag), swallow the release so it is not also a select.
            if let Some((_, moved)) = lock(&TAB_DRAG).take()
                && moved
            {
                interaction.pressed = None;
                return planned;
            }
            if let Some(index) = target {
                let (up_id, up_groups) = (id.clone(), groups.clone());
                planned.extend(plan(&interaction.hits, index, Event::MouseUp, move |control| {
                    EventArgs::MouseUp(MouseUpArgs { id: up_id, groups: up_groups, position, local, size, button, control })
                }));
                if interaction.pressed == Some(index) {
                    // A clean click focuses the element if it is focusable, otherwise
                    // it BLURS the current focus - like a browser moving activeElement
                    // to <body> when you click a non-focusable area. Mouse focus is
                    // not shown visually (no ring); only keyboard focus is.
                    match interaction.hits.get(index).and_then(|h| h.focus_index) {
                        Some(focus) => interaction.focused = Some(focus),
                        None => interaction.focused = None,
                    }
                    interaction.focus_visible = false;
                    // A tab-strip region fires its tab event (bubbling to the panel)
                    // instead of a plain click.
                    if interaction.hits.get(index).and_then(|h| h.tab).is_some() {
                        planned.extend(tab_click_up(&interaction.hits, index, id, groups));
                    } else {
                        planned.extend(plan(&interaction.hits, index, Event::Click, move |control| {
                            EventArgs::Click(ClickArgs { id, groups, position, local, size, button, control })
                        }));
                    }
                }
            }
            interaction.pressed = None;
        }
        MouseAction::Move => {
            // An active drag (image pan, text selection, scrollbar) consumes moves.
            if drag_move(position) {
                return planned;
            }
            // A tab drag reorders live as the mouse passes over other tabs, so the
            // dragged tab follows the cursor.
            if let Some(reorder) = tab_drag_move(&interaction.hits, target) {
                planned.push(reorder);
                return planned;
            }
            if let Some(index) = target {
                let (move_id, move_groups) = (id.clone(), groups.clone());
                planned.extend(plan(&interaction.hits, index, Event::MouseMove, move |control| {
                    EventArgs::MouseMove(MouseMoveArgs { id: move_id, groups: move_groups, position, local, size, control })
                }));
            }
            if interaction.hovered != target {
                interaction.hovered = target;
                begin_hover_timer(&interaction.hits, target);
                if let Some(index) = target {
                    planned.extend(plan(&interaction.hits, index, Event::Hover, move |control| {
                        EventArgs::Hover(HoverArgs { id, groups, position, local, size, control })
                    }));
                }
            }
        }
        MouseAction::ScrollUp => wheel_or_zoom(&interaction.hits, target, 1, (0, -1)),
        MouseAction::ScrollDown => wheel_or_zoom(&interaction.hits, target, -1, (0, 1)),
        MouseAction::ScrollLeft => apply_wheel(&interaction.hits, target, (-1, 0)),
        MouseAction::ScrollRight => apply_wheel(&interaction.hits, target, (1, 0)),
    }
    planned
}

/// The `(id, groups, local)` for the hit under the mouse. `local` is
/// content-relative (element origin + content inset subtracted), so a click maps
/// to e.g. a text-cursor index regardless of border/padding.
fn target_context(
    hits: &[Hit],
    target: Option<usize>,
    position: Position,
) -> (Option<String>, Vec<String>, Position, (u16, u16)) {
    target.and_then(|index| hits.get(index)).map_or((None, Vec::new(), position, (0, 0)), |hit| {
        let (inset_left, inset_top) = hit.content_inset;
        let local = Position {
            x: position.x.saturating_sub(hit.bounds.x).saturating_sub(inset_left),
            y: position.y.saturating_sub(hit.bounds.y).saturating_sub(inset_top),
        };
        // Report the CONTENT size (matching `local`, which is content-relative), so
        // handlers can map a click within the interactive area (e.g. wrapped text).
        (hit.id.clone(), hit.groups.clone(), local, hit.content_size)
    })
}

/// Apply a wheel delta `(dx, dy)` (in notches), starting at the innermost scroll
/// panel under the mouse and bubbling up: a panel that is already at its limit
/// in the requested direction passes the wheel to its nearest scroll ancestor (so
/// a full-screen page keeps scrolling once a nested panel is exhausted).
fn apply_wheel(hits: &[Hit], target: Option<usize>, delta: (i32, i32)) {
    let can_move = |current: u16, d: i32, max: u16| (d < 0 && current > 0) || (d > 0 && current < max);
    let step = |current: u16, d: i32, max: u16| -> u16 {
        let next = i32::from(current) + d;
        u16::try_from(next.clamp(0, i32::from(max))).unwrap_or(0)
    };
    let mut index = target;
    while let Some(i) = index {
        let Some(hit) = hits.get(i) else { return };
        if let Some(t) = &hit.scroll {
            let (off_x, off_y) = scroll_offset(&t.id);
            let (max_x, max_y) = t.max;
            // A horizontal-only scroll region (e.g. a tab strip) scrolls on the
            // vertical wheel too, since that is what users reach for.
            let dx = if max_x > 0 && max_y == 0 && delta.0 == 0 { delta.1 } else { delta.0 };
            if can_move(off_x, dx, max_x) || can_move(off_y, delta.1, max_y) {
                set_scroll_offset(&t.id, (step(off_x, dx, max_x), step(off_y, delta.1, max_y)));
                return;
            }
        }
        index = hit.parent;
    }
}

/// The new offset for a focused scroll panel when `key` is a scroll key, or
/// `None` if the key is not one the panel handles.
fn key_scroll(key: Key, target: &ScrollTarget) -> Option<(u16, u16)> {
    let (off_x, off_y) = scroll_offset(&target.id);
    let (max_x, max_y) = target.max;
    let page_y = target.view.1.saturating_sub(1).max(1);
    let sub = |value: u16, by: u16| value.saturating_sub(by);
    let add = |value: u16, by: u16, max: u16| value.saturating_add(by).min(max);
    let offset = match key {
        Key::Up => (off_x, sub(off_y, 1)),
        Key::Down => (off_x, add(off_y, 1, max_y)),
        Key::Left => (sub(off_x, 1), off_y),
        Key::Right => (add(off_x, 1, max_x), off_y),
        Key::PageUp => (off_x, sub(off_y, page_y)),
        Key::PageDown => (off_x, add(off_y, page_y, max_y)),
        Key::Home => (off_x, 0),
        Key::End => (off_x, max_y),
        _ => return None,
    };
    // If the panel cannot move in that direction (content fits, or it is already at
    // the edge), do not consume the key: let it bubble to a global handler.
    (offset != (off_x, off_y)).then_some(offset)
}

/// An in-progress scrollbar drag: which panel and axis, plus the geometry needed
/// to map a mouse position back to a scroll offset.
struct ScrollDrag {
    id: String,
    axis_y: bool,
    origin: u16,
    view: u16,
    content: u16,
    max: u16,
}

/// The active scrollbar drag, if the user pressed on a scrollbar thumb/track.
static SCROLL_DRAG: Mutex<Option<ScrollDrag>> = Mutex::new(None);

/// An in-progress image pan: which image, the pan at drag start, and where the
/// mouse started, so `Move` can offset the pan by the mouse delta.
struct ImageDrag {
    id: String,
    start_pan: (i32, i32),
    start: (u16, u16),
}

/// The active image pan drag, if the user pressed on a pannable image.
static IMAGE_DRAG: Mutex<Option<ImageDrag>> = Mutex::new(None);

/// An in-progress tab reorder drag (dynamic tabs): the dragged tab's CURRENT
/// index (it follows the cursor, reordering live) and whether it has moved yet.
static TAB_DRAG: Mutex<Option<(usize, bool)>> = Mutex::new(None);

/// The last mouse cell packed as `(x << 16) | y`, so custom-drawn widgets (the
/// tab strip) can highlight what is under the mouse without a hit per cell.
static LAST_MOUSE: AtomicU32 = AtomicU32::new(0);

/// The active tab index each tab panel last rendered, keyed by its scroll id, so a
/// panel can scroll the active tab into view only when it CHANGES (not every frame,
/// which would fight manual wheel scrolling).
static TAB_ACTIVE: Mutex<Option<std::collections::HashMap<String, usize>>> = Mutex::new(None);

/// Whether tab panel `key`'s active tab changed since its last render (records the
/// new value). True on the first render.
pub(crate) fn tab_active_changed(key: &str, active: usize) -> bool {
    let mut guard = lock(&TAB_ACTIVE);
    let map = guard.get_or_insert_with(std::collections::HashMap::new);
    let changed = map.get(key) != Some(&active);
    map.insert(key.to_owned(), active);
    changed
}

/// The last known mouse cell `(x, y)`.
pub(crate) fn last_mouse() -> (u16, u16) {
    let packed = LAST_MOUSE.load(Ordering::Relaxed);
    let x = u16::try_from(packed >> 16).unwrap_or(0);
    let y = u16::try_from(packed & 0xffff).unwrap_or(0);
    (x, y)
}

/// Apply a mouse move to whichever drag is active (image pan, text selection,
/// or scrollbar); returns true if one consumed the move. A cell is two pixels
/// tall, so vertical image-pan movement counts double.
fn drag_move(position: Position) -> bool {
    {
        let guard = lock(&IMAGE_DRAG);
        if let Some(drag) = guard.as_ref() {
            let dx = i32::from(position.x) - i32::from(drag.start.0);
            let dy = i32::from(position.y) - i32::from(drag.start.1);
            let pan = (drag.start_pan.0 + dx, drag.start_pan.1 + dy * 2);
            let zoom = image_view(&drag.id).0;
            set_image_view(&drag.id, zoom, pan);
            return true;
        }
    }
    {
        let mut guard = lock(&SELECTION);
        if let Some(selection) = guard.as_mut()
            && selection.dragging
        {
            selection.head = (position.x, position.y);
            return true;
        }
    }
    let guard = lock(&SCROLL_DRAG);
    if let Some(drag) = guard.as_ref() {
        apply_drag(drag, if drag.axis_y { position.y } else { position.x });
        return true;
    }
    false
}

/// A wheel notch over a zoomable image zooms it; otherwise it scrolls the nearest
/// scroll panel. `zoom_step` is +1 (in) or -1 (out); `wheel_delta` is the scroll.
fn wheel_or_zoom(hits: &[Hit], target: Option<usize>, zoom_step: i32, wheel_delta: (i32, i32)) {
    if let Some(index) = target
        && let Some(hit) = hits.get(index)
        && let Some(img) = &hit.image
        && img.zoom
    {
        zoom_image(&img.id, zoom_step);
    } else {
        apply_wheel(hits, target, wheel_delta);
    }
}

/// Apply a wheel notch (`step` = +1 zoom in, -1 out) to image `id`, clamped.
fn zoom_image(id: &str, step: i32) {
    let (zoom, pan) = image_view(id);
    let next = i32::from(zoom) + step * 10;
    let zoom = u16::try_from(next.clamp(10, 1000)).unwrap_or(zoom);
    set_image_view(id, zoom, pan);
}

/// A text selection: `anchor` is where the drag began, `head` follows the mouse
/// (both absolute screen cells). `dragging` is true until the mouse is released.
/// `scroll` remembers the enclosing scroll panel (id + last-seen offset) so the
/// selection can be shifted to follow the content as the panel scrolls.
#[derive(Clone)]
struct Selection {
    anchor: (u16, u16),
    head: (u16, u16),
    dragging: bool,
    scroll: Option<(String, u16, u16)>,
}

/// The current text selection, if any (drag over selectable text).
static SELECTION: Mutex<Option<Selection>> = Mutex::new(None);

/// Set when a selection drag just ended non-empty, so the copy runs after the
/// interaction lock is released (keeps the STATE-then-INTERACTION lock order).
static COPY_PENDING: AtomicBool = AtomicBool::new(false);

/// Whether `(x, y)` lies within any selectable element's text area.
fn over_selectable(hits: &[Hit], x: u16, y: u16) -> bool {
    hits.iter().filter_map(|hit| hit.selectable).any(|r| in_rect(r, x, y))
}

/// Whether `(x, y)` is inside `rect`.
fn in_rect(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x
        && x < rect.x.saturating_add(rect.width)
        && y >= rect.y
        && y < rect.y.saturating_add(rect.height)
}

/// Begin a text selection at `position` if the TOPMOST hit there (`target`) is
/// itself selectable at that cell, so an overlay (e.g. a translucent backdrop)
/// blocks selecting content dimmed beneath it. `None` if not over selectable text.
fn begin_selection(hits: &[Hit], target: Option<usize>, position: Position) -> Option<Selection> {
    let hit = target
        .and_then(|index| hits.get(index))
        .filter(|hit| hit.selectable.is_some_and(|rect| in_rect(rect, position.x, position.y)))?;
    let anchor = (position.x, position.y);
    let scroll = hit.in_scroll.as_ref().map(|(id, _)| {
        let (off_x, off_y) = scroll_offset(id);
        (id.clone(), off_x, off_y)
    });
    Some(Selection { anchor, head: anchor, dragging: true, scroll })
}

/// The selection normalized so `start` precedes `end` in reading order (top-to-
/// bottom, then left-to-right), or `None` if empty/absent.
fn selection_span(sel: Option<Selection>) -> Option<((u16, u16), (u16, u16))> {
    let sel = sel?;
    let a = (sel.anchor.1, sel.anchor.0);
    let b = (sel.head.1, sel.head.0);
    let ((ay, ax), (by, bx)) = if a <= b { (a, b) } else { (b, a) };
    Some(((ax, ay), (bx, by)))
}

/// Whether cell `(x, y)` falls within the inclusive reading-order range
/// `start..=end`.
fn in_selection(start: (u16, u16), end: (u16, u16), x: u16, y: u16) -> bool {
    let after_start = y > start.1 || (y == start.1 && x >= start.0);
    let before_end = y < end.1 || (y == end.1 && x <= end.0);
    after_start && before_end
}

/// Reverse-video the selected cells that lie within selectable text, applied to
/// the back buffer just before diffing (a transient overlay, not part of layout).
/// Selection highlight colors: a fixed, theme-independent pair. Reverse-video was
/// used before, but it went white-on-white on light backgrounds and turned empty
/// selected cells into stark blocks; a solid color pair stays readable anywhere.
const SELECTION_FG: crate::console::Color = crate::console::Color::Hex("#ffffff");
const SELECTION_BG: crate::console::Color = crate::console::Color::Hex("#3465a4");

/// Intersection of two rectangles (empty if they do not overlap).
fn intersect(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = a.x.saturating_add(a.width).min(b.x.saturating_add(b.width));
    let bottom = a.y.saturating_add(a.height).min(b.y.saturating_add(b.height));
    Rect { x, y, width: right.saturating_sub(x), height: bottom.saturating_sub(y) }
}

/// Shift the selection to track its scroll panel: when the panel's offset changed
/// since last frame, move `anchor`/`head` by the negative delta so the highlight
/// stays glued to the content (the selectable-rect clipping hides the off-screen
/// part). No-op for selections not inside a scroll panel.
fn follow_scroll() {
    let mut guard = lock(&SELECTION);
    let Some(sel) = guard.as_mut() else {
        return;
    };
    let Some((id, last_x, last_y)) = sel.scroll.clone() else {
        return;
    };
    let (cur_x, cur_y) = scroll_offset(&id);
    let shift = |value: u16, last: u16, cur: u16| -> u16 {
        let moved = i32::from(value) + i32::from(last) - i32::from(cur);
        u16::try_from(moved.clamp(0, i32::from(u16::MAX))).unwrap_or(0)
    };
    sel.anchor = (shift(sel.anchor.0, last_x, cur_x), shift(sel.anchor.1, last_y, cur_y));
    sel.head = (shift(sel.head.0, last_x, cur_x), shift(sel.head.1, last_y, cur_y));
    sel.scroll = Some((id, cur_x, cur_y));
}

fn apply_selection_overlay(buffer: &mut Buffer, hits: &[Hit]) {
    follow_scroll();
    let Some((start, end)) = selection_span(lock(&SELECTION).clone()) else {
        return;
    };
    let reverse = crate::console::Attribute::Reverse.bit();
    for hit in hits.iter().filter(|hit| hit.selectable.is_some()) {
        let Some(rect) = hit.selectable else {
            continue;
        };
        // Clip to the enclosing scroll panel's viewport, so a selection never
        // paints over rows scrolled out of view.
        let area = hit
            .in_scroll
            .as_ref()
            .and_then(|(id, _)| {
                hits.iter().find(|h| h.scroll.as_ref().is_some_and(|t| &t.id == id)).map(|h| h.bounds)
            })
            .map_or(rect, |viewport| intersect(rect, viewport));
        let mut y = area.y;
        let y_end = area.y.saturating_add(area.height);
        while y < y_end {
            let mut x = area.x;
            let x_end = area.x.saturating_add(area.width);
            while x < x_end {
                if in_selection(start, end, x, y)
                    && let Some(mut cell) = buffer.get(x, y)
                {
                    cell.foreground = SELECTION_FG;
                    cell.background = SELECTION_BG;
                    cell.attributes &= !reverse;
                    buffer.set(x, y, cell);
                }
                x = x.saturating_add(1);
            }
            y = y.saturating_add(1);
        }
    }
}

/// `a * b / c` in `u16`, computed in `u32` to avoid overflow (0 if `c` is 0).
fn muldiv(a: u16, b: u16, c: u16) -> u16 {
    (u32::from(a) * u32::from(b))
        .checked_div(u32::from(c))
        .and_then(|value| u16::try_from(value).ok())
        .unwrap_or(0)
}

/// If the mouse at `(x, y)` is on one of `hit`'s scrollbars, the drag it starts.
fn scrollbar_drag(hit: &Hit, x: u16, y: u16) -> Option<ScrollDrag> {
    let target = hit.scroll.as_ref()?;
    let (view_w, view_h) = target.view;
    // The bars are drawn in the content area, so start from the content origin
    // (bounds shifted by the box insets), not the outer bounds.
    let (inset_x, inset_y) = hit.content_inset;
    let ax = hit.bounds.x.saturating_add(inset_x);
    let ay = hit.bounds.y.saturating_add(inset_y);
    if target.bars.1 {
        let col = ax.saturating_add(view_w);
        if x == col && y >= ay && y < ay.saturating_add(view_h) {
            return Some(ScrollDrag {
                id: target.id.clone(),
                axis_y: true,
                origin: ay,
                view: view_h,
                content: target.content.1,
                max: target.max.1,
            });
        }
    }
    if target.bars.0 {
        let bar_row = ay.saturating_add(view_h);
        if y == bar_row && x >= ax && x < ax.saturating_add(view_w) {
            return Some(ScrollDrag {
                id: target.id.clone(),
                axis_y: false,
                origin: ax,
                view: view_w,
                content: target.content.0,
                max: target.max.0,
            });
        }
    }
    None
}

/// Set the dragged panel's offset from the mouse coordinate along the drag axis
/// (the mouse maps to the thumb centre).
fn apply_drag(drag: &ScrollDrag, coord: u16) {
    let thumb = muldiv(drag.view, drag.view, drag.content).clamp(1, drag.view.max(1));
    let span = drag.view.saturating_sub(thumb);
    let offset = if span == 0 {
        0
    } else {
        let pos = coord.saturating_sub(drag.origin).saturating_sub(thumb / 2);
        muldiv(drag.max, pos.min(span), span)
    };
    let (off_x, off_y) = scroll_offset(&drag.id);
    if drag.axis_y {
        set_scroll_offset(&drag.id, (off_x, offset));
    } else {
        set_scroll_offset(&drag.id, (offset, off_y));
    }
}


#[cfg(test)]
mod tests {
    use super::{
        Interaction, INTERACTION, Mutex, SCROLL, dispatch_key, dispatch_mouse, lock, scroll_offset,
    };
    use crate::components::layout::{Hit, Rect, ScrollTarget};
    use crate::console::{Key, KeyPress, MouseAction, MouseButton, MouseInput};

    /// A bare hit at `bounds`, focusable at `focus_index`, optionally a scroll panel.
    fn hit(bounds: Rect, focus_index: Option<usize>, scroll: Option<ScrollTarget>) -> Hit {
        Hit {
            id: None,
            groups: Vec::new(),
            data: None,
            title: None,
            tab_stop: focus_index.is_some(),
            backdrop: false,
            autofocus: false,
            bounds,
            content_inset: (0, 0),
            content_size: (bounds.width, bounds.height),
            handlers: Vec::new(),
            default_handlers: Vec::new(),
            focus_index,
            parent: None,
            scroll,
            selectable: None,
            in_scroll: None,
            image: None,
            tab: None,
        }
    }

    /// Serializes tests that touch the shared global engine state (they would
    /// otherwise race under the default parallel test runner).
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn set_hits(hits: Vec<Hit>) {
        *lock(&INTERACTION) =
            Some(Interaction { hits, focused: None, focus_visible: false, hovered: None, pressed: None });
    }

    fn focused() -> Option<usize> {
        lock(&INTERACTION).as_ref().and_then(|i| i.focused)
    }

    #[test]
    fn tab_cycles_focus() {
        let _guard = lock(&TEST_LOCK);
        let rect = Rect { x: 0, y: 0, width: 4, height: 1 };
        set_hits(vec![hit(rect, Some(0), None), hit(rect, Some(1), None)]);
        dispatch_key(KeyPress::new(Key::Tab));
        assert_eq!(focused(), Some(0));
        dispatch_key(KeyPress::new(Key::Tab));
        assert_eq!(focused(), Some(1));
        dispatch_key(KeyPress::new(Key::Tab));
        assert_eq!(focused(), Some(0)); // wraps around
        *lock(&INTERACTION) = None;
    }

    #[test]
    fn wheel_scrolls_panel() {
        let _guard = lock(&TEST_LOCK);
        let bounds = Rect { x: 0, y: 0, width: 10, height: 5 };
        let target = ScrollTarget {
            id: "list".to_owned(),
            max: (0, 20),
            view: (10, 5),
            content: (10, 25),
            bars: (false, true),
            keys: true,
        };
        set_hits(vec![hit(bounds, None, Some(target))]);
        *lock(&SCROLL) = None;
        dispatch_mouse(MouseInput { action: MouseAction::ScrollDown, button: MouseButton::Left, x: 2, y: 2 });
        assert_eq!(scroll_offset("list").1, 1);
        *lock(&INTERACTION) = None;
        *lock(&SCROLL) = None;
    }
}
