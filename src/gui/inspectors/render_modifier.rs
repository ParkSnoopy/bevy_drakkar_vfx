use gpui::prelude::*;
use gpui::{AnyView, Context, Entity, EventEmitter, Window, div, px};

// ====================
// Editor.
// ====================
use crate::gui::inspectors::enumeration::EnumInspector;
use crate::gui::inspectors::float::FloatInspector;
use crate::gui::inspectors::{Inspector, InspectorEvent};
use crate::gui::models::modifier::{
    XOrientMode,
    XOrientModifier,
    XParticleTexture,
    XParticleTextureModifier,
    XRenderModifier,
    XRoundModifier,
};
use crate::gui::primitives::dropdown_input::{Dropdown, DropdownItem, DropdownSizeVariant};
use crate::gui::primitives::events::DropdownEvent;
use crate::gui::styling::colors::*;
use crate::gui::styling::fonts::*;

pub struct RenderModifierInspector
{
    type_dropdown:         Entity<Dropdown>,
    current_modifier:      XRenderModifier,
    orient_mode_enum:      Entity<EnumInspector<XOrientMode>>,
    particle_texture_enum: Entity<EnumInspector<XParticleTexture>>,
    roundness_float:       Entity<FloatInspector>,
    _subscriptions:        Vec<gpui::Subscription>,
}

impl Inspector for RenderModifierInspector
{
    type Value = XRenderModifier;

    fn new(cx: &mut Context<Self>, initial: Self::Value) -> Self
    {
        let type_dropdown = cx.new(|cx| {
            let items = vec![
                DropdownItem {
                    text:   "Orient".to_string().into(),
                    icon:   None,
                    detail: None,
                },
                DropdownItem {
                    text:   "Particle Texture".to_string().into(),
                    icon:   None,
                    detail: None,
                },
                DropdownItem {
                    text:   "Round".to_string().into(),
                    icon:   None,
                    detail: None,
                },
            ];

            let selected_index = match &initial {
                XRenderModifier::XOrient(_) => Some(0),
                XRenderModifier::XParticleTexture(_) => Some(1),
                XRenderModifier::XRound(_) => Some(2),
            };

            Dropdown::new(cx)
                .with_items(items)
                .with_selected_index(selected_index)
                .with_size_variant(DropdownSizeVariant::Small)
        });

        let orient_mode_init = match &initial {
            XRenderModifier::XOrient(m) => m.mode.clone(),
            _ => XOrientMode::default(),
        };
        let texture_init = match &initial {
            XRenderModifier::XParticleTexture(m) => m.texture,
            _ => XParticleTexture::default(),
        };
        let roundness_init = match &initial {
            XRenderModifier::XRound(m) => m.roundness,
            _ => 1.0,
        };

        let orient_mode_enum = cx.new(|cx| EnumInspector::new(cx, orient_mode_init));
        let particle_texture_enum = cx.new(|cx| EnumInspector::new(cx, texture_init));
        let roundness_float = cx.new(|cx| FloatInspector::new(cx, roundness_init));

        let dropdown_subscription = cx.subscribe(
            &type_dropdown,
            |this, _dropdown, event: &DropdownEvent, cx| {
                let DropdownEvent::SelectionChanged(index) = event;
                this.on_type_changed(*index, cx);
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        );

        let mut subscriptions = vec![dropdown_subscription];

        subscriptions.push(cx.subscribe(
            &orient_mode_enum,
            |this, _entity, _event: &InspectorEvent<XOrientMode>, cx| {
                let mode = this.orient_mode_enum.read(cx).get_value(cx);
                this.current_modifier = XRenderModifier::XOrient(XOrientModifier { mode });
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        ));

        subscriptions.push(cx.subscribe(
            &particle_texture_enum,
            |this, _entity, _event: &InspectorEvent<XParticleTexture>, cx| {
                let texture = this.particle_texture_enum.read(cx).get_value(cx);
                this.current_modifier =
                    XRenderModifier::XParticleTexture(XParticleTextureModifier { texture });
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        ));

        subscriptions.push(cx.subscribe(
            &roundness_float,
            |this, _entity, _event: &InspectorEvent<f32>, cx| {
                let roundness = this.roundness_float.read(cx).get_value(cx);
                this.current_modifier = XRenderModifier::XRound(XRoundModifier { roundness });
                cx.emit(InspectorEvent::Updated {
                    v: this.get_value(cx),
                });
            },
        ));

        Self {
            type_dropdown,
            current_modifier: initial,
            orient_mode_enum,
            particle_texture_enum,
            roundness_float,
            _subscriptions: subscriptions,
        }
    }

    fn get_value<T>(&self, cx: &Context<T>) -> Self::Value
    {
        match &self.current_modifier {
            XRenderModifier::XOrient(_) => {
                let mode = self.orient_mode_enum.read(cx).get_value(cx);
                XRenderModifier::XOrient(XOrientModifier { mode })
            }
            XRenderModifier::XParticleTexture(_) => {
                let texture = self.particle_texture_enum.read(cx).get_value(cx);
                XRenderModifier::XParticleTexture(XParticleTextureModifier { texture })
            }
            XRenderModifier::XRound(_) => {
                let roundness = self.roundness_float.read(cx).get_value(cx);
                XRenderModifier::XRound(XRoundModifier { roundness })
            }
        }
    }
}

impl EventEmitter<InspectorEvent<XRenderModifier>> for RenderModifierInspector {}

impl RenderModifierInspector
{
    fn on_type_changed(&mut self, type_index: usize, cx: &mut Context<Self>)
    {
        match type_index {
            0 => {
                let mode = self.orient_mode_enum.read(cx).get_value(cx);
                self.current_modifier = XRenderModifier::XOrient(XOrientModifier { mode });
            }
            1 => {
                let texture = self.particle_texture_enum.read(cx).get_value(cx);
                self.current_modifier =
                    XRenderModifier::XParticleTexture(XParticleTextureModifier { texture });
            }
            2 => {
                let roundness = self.roundness_float.read(cx).get_value(cx);
                self.current_modifier = XRenderModifier::XRound(XRoundModifier { roundness });
            }
            _ => {
                let mode = self.orient_mode_enum.read(cx).get_value(cx);
                self.current_modifier = XRenderModifier::XOrient(XOrientModifier { mode });
            }
        }
    }

    fn render_field_row(&self, label: &str, content: AnyView) -> impl IntoElement
    {
        div()
            .flex()
            .items_center()
            .gap_2()
            .mb_1()
            .child(
                div().w(px(140.0)).flex().justify_end().pr_2().child(
                    with_default_font(div())
                        .text_xs()
                        .text_color(text_muted())
                        .child(format!("{}:", label)),
                ),
            )
            .child(div().flex_1().child(content))
    }
}

impl Render for RenderModifierInspector
{
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement
    {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .mb_2()
                    .child(
                        div().w_20().flex().justify_end().pr_2().child(
                            with_default_font(div())
                                .text_xs()
                                .text_color(text_muted())
                                .child("Type:"),
                        ),
                    )
                    .child(div().flex_1().child(self.type_dropdown.clone())),
            )
            .child(match &self.current_modifier {
                XRenderModifier::XOrient(_) => div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.render_field_row("Mode", self.orient_mode_enum.clone().into())),
                XRenderModifier::XParticleTexture(_) => div().flex().flex_col().gap_2().child(
                    self.render_field_row("Texture", self.particle_texture_enum.clone().into()),
                ),
                XRenderModifier::XRound(_) => {
                    div().flex().flex_col().gap_2().child(
                        self.render_field_row("Roundness", self.roundness_float.clone().into()),
                    )
                }
            })
    }
}
