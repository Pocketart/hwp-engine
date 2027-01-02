//! The canvas context of the painter.
//!
//! Each call from Rust to the browser costs time. This context keeps the state of the canvas in Rust. Before it draws,
//! it sends only the values that are not in the browser yet. A `save` reaches the browser only if something changes
//! that this context does not keep, such as the clip.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::JsValue;
use web_sys::{CanvasGradient, CanvasPattern, CanvasRenderingContext2d, CanvasWindingRule};

/// The same names as `DomMatrix`, without an object of the browser.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Matrix([f64; 6]);

impl Matrix {
    const IDENTITY: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub(super) fn a(&self) -> f64 {
        self.0[0]
    }
    pub(super) fn b(&self) -> f64 {
        self.0[1]
    }
    pub(super) fn c(&self) -> f64 {
        self.0[2]
    }
    pub(super) fn d(&self) -> f64 {
        self.0[3]
    }
    pub(super) fn e(&self) -> f64 {
        self.0[4]
    }
    pub(super) fn f(&self) -> f64 {
        self.0[5]
    }
    pub(super) fn values(&self) -> [f64; 6] {
        self.0
    }
}

/// The size of a text with the font of the context, in units of the page.
#[derive(Clone, Copy, Debug)]
pub(super) struct TextExtent {
    pub(super) width: f64,
    pub(super) left: f64,
    pub(super) right: f64,
}

/// A font that this context has used, and the texts that the browser has measured with it.
struct Face {
    descriptor: String,
    /// The browser writes the name of a font in its own form.
    name: Option<String>,
    extents: HashMap<String, Option<TextExtent>>,
}

#[derive(Clone)]
enum Fill {
    Color(Rc<str>),
    Gradient(Rc<CanvasGradient>),
    Pattern(Rc<CanvasPattern>),
}

impl PartialEq for Fill {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Color(a), Self::Color(b)) => a == b,
            (Self::Gradient(a), Self::Gradient(b)) => Rc::ptr_eq(a, b),
            (Self::Pattern(a), Self::Pattern(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// The values that this context keeps.
#[derive(Clone)]
struct State {
    transform: Matrix,
    /// The place in `faces`.
    font: usize,
    align: Rc<str>,
    baseline: Rc<str>,
    fill: Fill,
    stroke: Rc<str>,
    alpha: f64,
    line_width: f32,
    line_cap: Rc<str>,
    line_join: Rc<str>,
    dash: Rc<[f64]>,
}

/// An open `save`.
struct Scope {
    state: State,
    /// What the browser had when it got this `save`. `None`: it did not get it.
    browser: Option<State>,
}

struct Inner {
    browser: CanvasRenderingContext2d,
    wanted: RefCell<State>,
    sent: RefCell<State>,
    scopes: RefCell<Vec<Scope>>,
    faces: RefCell<Vec<Face>>,
}

/// All copies are the same context.
#[derive(Clone)]
pub(super) struct Context(Rc<Inner>);

/// Gives the browser a value that it does not have yet.
fn send<T: Clone + PartialEq>(wanted: &T, sent: &mut T, set: impl FnOnce(&T)) {
    if wanted != sent {
        set(wanted);
        sent.clone_from(wanted);
    }
}

macro_rules! text_setters {
    ($($name:ident($field:ident)),* $(,)?) => {$(
        pub(super) fn $name(&self, value: &str) {
            let kept = &mut self.0.wanted.borrow_mut().$field;
            if &**kept != value {
                *kept = value.into();
            }
        }
    )*};
}

/// The parts of a path. They need the transform, and no other value.
macro_rules! path_calls {
    ($($name:ident($($value:ident),*) $(-> $result:ty)?;)*) => {$(
        pub(super) fn $name(&self, $($value: f64),*) $(-> $result)? {
            self.send_transform();
            self.0.browser.$name($($value),*)
        }
    )*};
}

/// Values of the browser that this context does not keep.
macro_rules! other_setters {
    ($($name:ident($kind:ty) $(-> $result:ty)?;)*) => {$(
        pub(super) fn $name(&self, value: $kind) $(-> $result)? {
            self.change(|browser| browser.$name(value))
        }
    )*};
}

impl Context {
    /// The painter starts with the values of a new canvas. An earlier paint can leave other ones.
    pub(super) fn new(browser: CanvasRenderingContext2d) -> Self {
        let first = State {
            transform: Matrix::IDENTITY,
            font: 0,
            align: "start".into(),
            baseline: "alphabetic".into(),
            fill: Fill::Color("#000000".into()),
            stroke: "#000000".into(),
            alpha: 1.0,
            line_width: 1.0,
            line_cap: "butt".into(),
            line_join: "miter".into(),
            dash: [].into(),
        };
        let face = Face {
            descriptor: "10px sans-serif".into(),
            name: None,
            extents: HashMap::new(),
        };
        let _ = browser.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        browser.set_font(&face.descriptor);
        browser.set_text_align(&first.align);
        browser.set_text_baseline(&first.baseline);
        browser.set_fill_style_str("#000000");
        browser.set_stroke_style_str(&first.stroke);
        browser.set_global_alpha(first.alpha);
        browser.set_line_width(1.0);
        browser.set_line_cap(&first.line_cap);
        browser.set_line_join(&first.line_join);
        let _ = browser.set_line_dash(&js_sys::Array::new());
        Self(Rc::new(Inner {
            browser,
            wanted: RefCell::new(first.clone()),
            sent: RefCell::new(first),
            scopes: RefCell::default(),
            faces: RefCell::new(vec![face]),
        }))
    }

    pub(super) fn save(&self) {
        self.0.scopes.borrow_mut().push(Scope {
            state: self.0.wanted.borrow().clone(),
            browser: None,
        });
    }

    pub(super) fn restore(&self) {
        let Some(scope) = self.0.scopes.borrow_mut().pop() else {
            return;
        };
        if let Some(sent) = scope.browser {
            self.0.browser.restore();
            *self.0.sent.borrow_mut() = sent;
        }
        *self.0.wanted.borrow_mut() = scope.state;
    }

    /// Changes something that this context does not keep. The next `restore` brings the old value back.
    pub(super) fn change<R>(&self, act: impl FnOnce(&CanvasRenderingContext2d) -> R) -> R {
        if let Some(scope) = self.0.scopes.borrow_mut().last_mut() {
            scope.browser.get_or_insert_with(|| {
                self.0.browser.save();
                self.0.sent.borrow().clone()
            });
        }
        act(&self.0.browser)
    }

    /// Asks the browser for something. The canvas stays as it is.
    pub(super) fn ask<R>(&self, question: impl FnOnce(&CanvasRenderingContext2d) -> R) -> R {
        question(&self.0.browser)
    }

    /// Code that draws on the context of the browser. The state is the same after it.
    pub(super) fn browser<R>(&self, draw: impl FnOnce(&CanvasRenderingContext2d) -> R) -> R {
        self.send_for_text();
        self.send_for_stroke();
        self.send_for_fill();
        self.0.browser.save();
        let result = draw(&self.0.browser);
        self.0.browser.restore();
        result
    }

    fn send_transform(&self) {
        let Inner { browser, sent, .. } = &*self.0;
        let wanted = self.0.wanted.borrow();
        send(
            &wanted.transform,
            &mut sent.borrow_mut().transform,
            |matrix| {
                let [a, b, c, d, e, f] = matrix.0;
                let _ = browser.set_transform(a, b, c, d, e, f);
            },
        );
    }

    fn send_for_fill(&self) {
        self.send_transform();
        let Inner { browser, sent, .. } = &*self.0;
        let (wanted, sent) = (self.0.wanted.borrow(), &mut *sent.borrow_mut());
        send(&wanted.fill, &mut sent.fill, |fill| match fill {
            Fill::Color(color) => browser.set_fill_style_str(color),
            Fill::Gradient(gradient) => browser.set_fill_style_canvas_gradient(gradient),
            Fill::Pattern(pattern) => browser.set_fill_style_canvas_pattern(pattern),
        });
        send(&wanted.alpha, &mut sent.alpha, |alpha| {
            browser.set_global_alpha(*alpha)
        });
    }

    fn send_for_stroke(&self) {
        self.send_transform();
        let Inner { browser, sent, .. } = &*self.0;
        let (wanted, sent) = (self.0.wanted.borrow(), &mut *sent.borrow_mut());
        send(&wanted.stroke, &mut sent.stroke, |color| {
            browser.set_stroke_style_str(color)
        });
        send(&wanted.alpha, &mut sent.alpha, |alpha| {
            browser.set_global_alpha(*alpha)
        });
        send(&wanted.line_width, &mut sent.line_width, |width| {
            browser.set_line_width(f64::from(*width))
        });
        send(&wanted.line_cap, &mut sent.line_cap, |cap| {
            browser.set_line_cap(cap)
        });
        send(&wanted.line_join, &mut sent.line_join, |join| {
            browser.set_line_join(join)
        });
        send(&wanted.dash, &mut sent.dash, |dash| {
            let list: js_sys::Array = dash.iter().map(|value| JsValue::from(*value)).collect();
            let _ = browser.set_line_dash(&list);
        });
    }

    fn send_for_text(&self) {
        let Inner { browser, sent, .. } = &*self.0;
        let (wanted, sent) = (self.0.wanted.borrow(), &mut *sent.borrow_mut());
        send(&wanted.font, &mut sent.font, |font| {
            browser.set_font(&self.0.faces.borrow()[*font].descriptor)
        });
        send(&wanted.align, &mut sent.align, |align| {
            browser.set_text_align(align)
        });
        send(&wanted.baseline, &mut sent.baseline, |baseline| {
            browser.set_text_baseline(baseline)
        });
    }

    pub(super) fn get_transform(&self) -> Result<Matrix, JsValue> {
        Ok(self.0.wanted.borrow().transform)
    }

    /// As in the browser, a value that is not a number stops the change.
    pub(super) fn transform(
        &self,
        a: f64,
        b: f64,
        c: f64,
        d: f64,
        e: f64,
        f: f64,
    ) -> Result<(), JsValue> {
        let m = self.0.wanted.borrow().transform.0;
        self.set_transform(
            m[0] * a + m[2] * b,
            m[1] * a + m[3] * b,
            m[0] * c + m[2] * d,
            m[1] * c + m[3] * d,
            m[0] * e + m[2] * f + m[4],
            m[1] * e + m[3] * f + m[5],
        )
    }

    pub(super) fn translate(&self, x: f64, y: f64) -> Result<(), JsValue> {
        self.transform(1.0, 0.0, 0.0, 1.0, x, y)
    }

    pub(super) fn scale(&self, x: f64, y: f64) -> Result<(), JsValue> {
        self.transform(x, 0.0, 0.0, y, 0.0, 0.0)
    }

    pub(super) fn rotate(&self, angle: f64) -> Result<(), JsValue> {
        let (sin, cos) = angle.sin_cos();
        self.transform(cos, sin, -sin, cos, 0.0, 0.0)
    }

    pub(super) fn set_transform(
        &self,
        a: f64,
        b: f64,
        c: f64,
        d: f64,
        e: f64,
        f: f64,
    ) -> Result<(), JsValue> {
        let values = [a, b, c, d, e, f];
        if values.iter().all(|value| value.is_finite()) {
            self.0.wanted.borrow_mut().transform = Matrix(values);
        }
        Ok(())
    }

    pub(super) fn set_font(&self, descriptor: &str) {
        let mut faces = self.0.faces.borrow_mut();
        let font = &mut self.0.wanted.borrow_mut().font;
        if faces[*font].descriptor == descriptor {
            return;
        }
        *font = faces
            .iter()
            .position(|face| face.descriptor == descriptor)
            .unwrap_or_else(|| {
                faces.push(Face {
                    descriptor: descriptor.into(),
                    name: None,
                    extents: HashMap::new(),
                });
                faces.len() - 1
            });
    }

    /// The name of the font as the browser writes it.
    pub(super) fn font(&self) -> String {
        let font = self.0.wanted.borrow().font;
        if let Some(name) = &self.0.faces.borrow()[font].name {
            return name.clone();
        }
        self.send_for_text();
        let name = self.0.browser.font();
        self.0.faces.borrow_mut()[font].name = Some(name.clone());
        name
    }

    /// The size of a text. The browser measures each text one time for each font.
    pub(super) fn measure_text(&self, text: &str) -> Option<TextExtent> {
        let (font, kept) = {
            let wanted = self.0.wanted.borrow();
            (wanted.font, matches!(&*wanted.align, "start" | "left"))
        };
        if let Some(known) = self.0.faces.borrow()[font]
            .extents
            .get(text)
            .filter(|_| kept)
        {
            return *known;
        }
        self.send_for_text();
        let extent = self
            .0
            .browser
            .measure_text(text)
            .ok()
            .map(|metrics| TextExtent {
                width: metrics.width(),
                left: metrics.actual_bounding_box_left(),
                right: metrics.actual_bounding_box_right(),
            });
        if kept {
            self.0.faces.borrow_mut()[font]
                .extents
                .insert(text.into(), extent);
        }
        extent
    }

    text_setters! {
        set_stroke_style_str(stroke),
        set_line_cap(line_cap),
        set_line_join(line_join),
        set_text_align(align),
        set_text_baseline(baseline),
    }

    pub(super) fn set_fill_style_str(&self, value: &str) {
        let fill = &mut self.0.wanted.borrow_mut().fill;
        if !matches!(fill, Fill::Color(color) if &**color == value) {
            *fill = Fill::Color(value.into());
        }
    }

    pub(super) fn set_fill_style_canvas_gradient(&self, gradient: &CanvasGradient) {
        self.0.wanted.borrow_mut().fill = Fill::Gradient(Rc::new(gradient.clone()));
    }

    pub(super) fn set_fill_style_canvas_pattern(&self, pattern: &CanvasPattern) {
        self.0.wanted.borrow_mut().fill = Fill::Pattern(Rc::new(pattern.clone()));
    }

    pub(super) fn line_join(&self) -> Rc<str> {
        self.0.wanted.borrow().line_join.clone()
    }

    /// The browser keeps the width as a number of 32 bits, and ignores a width that is not positive.
    pub(super) fn set_line_width(&self, width: f64) {
        let width = width as f32;
        if width.is_finite() && width > 0.0 {
            self.0.wanted.borrow_mut().line_width = width;
        }
    }

    pub(super) fn line_width(&self) -> f64 {
        f64::from(self.0.wanted.borrow().line_width)
    }

    pub(super) fn set_line_dash(&self, intervals: &[f64]) {
        let dash = &mut self.0.wanted.borrow_mut().dash;
        if **dash != *intervals {
            *dash = intervals.into();
        }
    }

    /// The browser ignores a value that is not from 0 to 1.
    pub(super) fn set_global_alpha(&self, alpha: f64) {
        if (0.0..=1.0).contains(&alpha) {
            self.0.wanted.borrow_mut().alpha = alpha;
        }
    }

    pub(super) fn global_alpha(&self) -> f64 {
        self.0.wanted.borrow().alpha
    }

    other_setters! {
        set_filter(&str);
        set_global_composite_operation(&str) -> Result<(), JsValue>;
        set_image_smoothing_enabled(bool);
        set_line_dash_offset(f64);
        set_miter_limit(f64);
        set_shadow_blur(f64);
        set_shadow_color(&str);
        set_shadow_offset_x(f64);
        set_shadow_offset_y(f64);
    }

    pub(super) fn image_smoothing_enabled(&self) -> bool {
        self.0.browser.image_smoothing_enabled()
    }

    pub(super) fn begin_path(&self) {
        self.0.browser.begin_path();
    }

    pub(super) fn close_path(&self) {
        self.0.browser.close_path();
    }

    path_calls! {
        arc(x, y, radius, start, end) -> Result<(), JsValue>;
        arc_to(x1, y1, x2, y2, radius) -> Result<(), JsValue>;
        bezier_curve_to(x1, y1, x2, y2, x, y);
        clear_rect(x, y, width, height);
        ellipse(x, y, rx, ry, turn, start, end) -> Result<(), JsValue>;
        line_to(x, y);
        move_to(x, y);
        quadratic_curve_to(x1, y1, x, y);
        rect(x, y, width, height);
    }

    pub(super) fn clip(&self) {
        self.change(|browser| browser.clip());
    }

    pub(super) fn clip_with_canvas_winding_rule(&self, rule: CanvasWindingRule) {
        self.change(|browser| browser.clip_with_canvas_winding_rule(rule));
    }

    pub(super) fn fill(&self) {
        self.send_for_fill();
        self.0.browser.fill();
    }

    pub(super) fn fill_with_canvas_winding_rule(&self, rule: CanvasWindingRule) {
        self.send_for_fill();
        self.0.browser.fill_with_canvas_winding_rule(rule);
    }

    pub(super) fn fill_rect(&self, x: f64, y: f64, width: f64, height: f64) {
        self.send_for_fill();
        self.0.browser.fill_rect(x, y, width, height);
    }

    pub(super) fn fill_text(&self, text: &str, x: f64, y: f64) -> Result<(), JsValue> {
        self.send_for_text();
        self.send_for_fill();
        self.0.browser.fill_text(text, x, y)
    }

    pub(super) fn stroke(&self) {
        self.send_for_stroke();
        self.0.browser.stroke();
    }

    pub(super) fn stroke_rect(&self, x: f64, y: f64, width: f64, height: f64) {
        self.send_for_stroke();
        self.0.browser.stroke_rect(x, y, width, height);
    }

    pub(super) fn stroke_text(&self, text: &str, x: f64, y: f64) -> Result<(), JsValue> {
        self.send_for_text();
        self.send_for_stroke();
        self.0.browser.stroke_text(text, x, y)
    }

    pub(super) fn draw_picture(
        &self,
        draw: impl FnOnce(&CanvasRenderingContext2d) -> Result<(), JsValue>,
    ) {
        self.send_for_fill();
        let _ = draw(&self.0.browser);
    }
}
