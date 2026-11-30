use gpui::prelude::*;
use gpui::{Context, IntoElement, ParentElement, Styled, Window, div, px};

use crate::gui::styling::colors::*;

pub struct BottomStatusBar
{
    pub version: String,
    pub git_sha: String,
}

impl BottomStatusBar
{
    pub fn new() -> Self
    {
        let version = env!("CARGO_PKG_VERSION").to_string();
        let git_sha = "unknown".to_string();
        Self { version, git_sha }
    }
}

impl Render for BottomStatusBar
{
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement
    {
        div()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .py_2()
            .bg(background_darker())
            .border_t_1()
            .border_color(border_separator())
            .text_color(text_secondary())
            .text_size(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(format!("v{}", self.version))
                    .child("•")
                    .child(format!("git:{}", self.git_sha)),
            )
    }
}
