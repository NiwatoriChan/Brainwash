//! Ergonomic Rune callback helpers and prelude for built-in and custom modules.

use rune::TextEdit;

pub use crate::modules::api::*;
pub use crate::modules::registry::ModuleRegistry;
pub use crate::shell::AppShell;
pub use crate::theme::{self, Tokens};
pub use mybrain_core::events_bus::AppEvent;
pub use mybrain_core::note::NoteId;

/// Bind a Rune `text_input` directly to a `TextEdit` field on module `M`
/// via `El::on_edit_opt`, with zero unsafe code and zero hardcoded `AppShell` fields.
pub fn bind_text_edit<M: Module + 'static>(
    field: fn(&mut M) -> &mut TextEdit,
) -> impl for<'a> Fn(&'a mut AppShell) -> Option<&'a mut TextEdit> + 'static {
    move |s: &mut AppShell| s.module_mut::<M>().map(field)
}

/// Bind a Rune `text_input` to a `TextEdit` field on a specific instance of module `M`
/// identified by its canonical ID or alias.
pub fn bind_text_edit_by_id<M: Module + 'static>(
    id: &'static str,
    field: fn(&mut M) -> &mut TextEdit,
) -> impl for<'a> Fn(&'a mut AppShell) -> Option<&'a mut TextEdit> + 'static {
    move |s: &mut AppShell| s.module_by_id_mut::<M>(id).map(field)
}

/// Construct a Rune callback that mutates module `M` directly.
pub fn on_module<M: Module + 'static>(
    f: impl Fn(&mut M) + 'static,
) -> impl Fn(&mut AppShell) + 'static {
    move |s: &mut AppShell| {
        if let Some(m) = s.module_mut::<M>() {
            f(m);
        }
    }
}

/// Construct a Rune callback that mutates a specific instance of module `M` by ID.
pub fn on_module_by_id<M: Module + 'static>(
    id: &'static str,
    f: impl Fn(&mut M) + 'static,
) -> impl Fn(&mut AppShell) + 'static {
    move |s: &mut AppShell| {
        if let Some(m) = s.module_by_id_mut::<M>(id) {
            f(m);
        }
    }
}

/// Construct a Rune callback that mutates module `M` with a full [`ModuleContext`]
/// and automatically drains any emitted [`AppEvent`]s afterward.
pub fn on_module_ctx<M: Module + 'static>(
    f: impl Fn(&mut M, &mut ModuleContext) + 'static,
) -> impl Fn(&mut AppShell) + 'static {
    move |s: &mut AppShell| {
        s.with_module_mut::<M, _>(|m, ctx| f(m, ctx));
    }
}

/// Construct a Rune callback that mutates a specific instance of module `M` by ID
/// with a full [`ModuleContext`] and automatically drains any emitted [`AppEvent`]s afterward.
pub fn on_module_ctx_by_id<M: Module + 'static>(
    id: &'static str,
    f: impl Fn(&mut M, &mut ModuleContext) + 'static,
) -> impl Fn(&mut AppShell) + 'static {
    move |s: &mut AppShell| {
        s.with_module_by_id_mut::<M, _>(id, |m, ctx| f(m, ctx));
    }
}
