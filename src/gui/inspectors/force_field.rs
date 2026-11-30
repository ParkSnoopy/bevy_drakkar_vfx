use gpui::prelude::*;
use gpui::{Context, Entity, Window, div};

// ====================
// Editor.
// ====================
use crate::gui::expr::XExpr;
use crate::gui::inspectors::float::FloatInspector;
use crate::gui::inspectors::{Inspector, InspectorEvent};
use crate::gui::models::modifier::XForceFieldSource;
use crate::gui::primitives::vec3_input::Vec3Input;
use crate::gui::styling::colors::*;
use crate::gui::styling::fonts::*;

pub struct ForceFieldSourceInspector
{
    origin:               Entity<Vec3Input>,
    radius:               Entity<FloatInspector>,
    influence_dist:       Entity<FloatInspector>,
    attraction_accel:     Entity<FloatInspector>,
    max_attraction_speed: Entity<FloatInspector>,
    shell_half_thickness: Option<XExpr>,
    sticky_factor:        Option<XExpr>,

    _subscriptions: Vec<gpui::Subscription>,
}

impl Inspector for ForceFieldSourceInspector
{
    type Value = XForceFieldSource;

    fn new(cx: &mut Context<Self>, initial: Self::Value) -> Self
    {
        let origin_vec3 =
            if let crate::gui::expr::XExpr::Lit(crate::gui::expr::XValue::Vec3(x, y, z)) =
                &initial.origin
            {
                bevy::math::Vec3::new(*x, *y, *z)
            } else {
                bevy::math::Vec3::ZERO
            };

        let origin = cx.new(|cx| Vec3Input::with_value(cx, origin_vec3));

        let radius = cx.new(|cx| {
            FloatInspector::new(
                cx,
                if let crate::gui::expr::XExpr::Lit(crate::gui::expr::XValue::Float(f)) =
                    &initial.radius
                {
                    *f
                } else {
                    1.0
                },
            )
        });
        let influence_dist = cx.new(|cx| {
            FloatInspector::new(
                cx,
                if let crate::gui::expr::XExpr::Lit(crate::gui::expr::XValue::Float(f)) =
                    &initial.influence_dist
                {
                    *f
                } else {
                    10.0
                },
            )
        });
        let attraction_accel = cx.new(|cx| {
            FloatInspector::new(
                cx,
                if let crate::gui::expr::XExpr::Lit(crate::gui::expr::XValue::Float(f)) =
                    &initial.attraction_accel
                {
                    *f
                } else {
                    10.0
                },
            )
        });
        let max_attraction_speed = cx.new(|cx| {
            FloatInspector::new(
                cx,
                if let crate::gui::expr::XExpr::Lit(crate::gui::expr::XValue::Float(f)) =
                    &initial.max_attraction_speed
                {
                    *f
                } else {
                    5.0
                },
            )
        });

        let mut subscriptions = Vec::new();

        subscriptions.push(cx.subscribe(
            &origin,
            |this, _entity, _event: &crate::gui::primitives::events::Vec3InputEvent, cx| {
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        ));
        subscriptions.push(cx.subscribe(
            &radius,
            |this, _entity, _event: &InspectorEvent<f32>, cx| {
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        ));
        subscriptions.push(cx.subscribe(
            &influence_dist,
            |this, _entity, _event: &InspectorEvent<f32>, cx| {
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        ));
        subscriptions.push(cx.subscribe(
            &attraction_accel,
            |this, _entity, _event: &InspectorEvent<f32>, cx| {
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        ));
        subscriptions.push(cx.subscribe(
            &max_attraction_speed,
            |this, _entity, _event: &InspectorEvent<f32>, cx| {
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        ));

        Self {
            origin,
            radius,
            influence_dist,
            attraction_accel,
            max_attraction_speed,
            shell_half_thickness: initial.shell_half_thickness,
            sticky_factor: initial.sticky_factor,
            _subscriptions: subscriptions,
        }
    }

    fn get_value<T>(&self, cx: &Context<T>) -> Self::Value
    {
        let origin_vec3 = self.origin.read(cx).get_value(cx);
        let origin = crate::gui::expr::XExpr::lit(crate::gui::expr::XValue::vec3(
            origin_vec3.x,
            origin_vec3.y,
            origin_vec3.z,
        ));

        let radius = crate::gui::expr::XExpr::lit(self.radius.read(cx).get_value(cx));
        let influence_dist =
            crate::gui::expr::XExpr::lit(self.influence_dist.read(cx).get_value(cx));
        let attraction_accel =
            crate::gui::expr::XExpr::lit(self.attraction_accel.read(cx).get_value(cx));
        let max_attraction_speed =
            crate::gui::expr::XExpr::lit(self.max_attraction_speed.read(cx).get_value(cx));

        XForceFieldSource {
            origin,
            radius,
            influence_dist,
            attraction_accel,
            max_attraction_speed,
            shell_half_thickness: self.shell_half_thickness.clone(),
            sticky_factor: self.sticky_factor.clone(),
        }
    }
}

impl Render for ForceFieldSourceInspector
{
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement
    {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().w_20().flex().justify_end().child(
                            with_default_font(div())
                                .text_xs()
                                .text_color(text_muted())
                                .child("Origin:"),
                        ),
                    )
                    .child(div().flex_1().child(self.origin.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().w_20().flex().justify_end().child(
                            with_default_font(div())
                                .text_xs()
                                .text_color(text_muted())
                                .child("Radius:"),
                        ),
                    )
                    .child(div().flex_1().child(self.radius.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().w_20().flex().justify_end().child(
                            with_default_font(div())
                                .text_xs()
                                .text_color(text_muted())
                                .child("Influence:"),
                        ),
                    )
                    .child(div().flex_1().child(self.influence_dist.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().w_20().flex().justify_end().child(
                            with_default_font(div())
                                .text_xs()
                                .text_color(text_muted())
                                .child("Accel:"),
                        ),
                    )
                    .child(div().flex_1().child(self.attraction_accel.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().w_20().flex().justify_end().child(
                            with_default_font(div())
                                .text_xs()
                                .text_color(text_muted())
                                .child("Max Speed:"),
                        ),
                    )
                    .child(div().flex_1().child(self.max_attraction_speed.clone())),
            )
    }
}

impl
    gpui::EventEmitter<
        crate::gui::inspectors::InspectorEvent<crate::gui::models::modifier::XForceFieldSource>,
    > for ForceFieldSourceInspector
{
}
