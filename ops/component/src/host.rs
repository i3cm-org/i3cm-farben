//! The kernel's connection as a trait, so that the flows of the component can be tested natively
//! against a fake host (`src/fake.rs`). In the component the trait is implemented by the WIT
//! binding (`src/lib.rs`), one method per host function, without logic of its own.
//!
//! Answers and errors stay JSON text as the kernel gives them: an error of the kernel is a JSON
//! error object with `error_id` and `status`, and the component returns it unchanged where it
//! cannot go on, so it keeps its status.

/// The host functions the module uses, in the form of `i3cm:module@0.12.0`.
pub trait Host: Sized {
    /// The account this handle acts as.
    fn me(&self) -> String;
    /// One object as JSON, with `references`; only what the identity may read.
    fn get(&self, id: &str) -> Result<String, String>;
    /// Objects of a type: `{"equals": {…}}` answers an array, `{"where", "after", "limit"}` a page
    /// `{"items", "next"}`.
    fn query(&self, ty: &str, filter: &str) -> Result<String, String>;
    /// Ids of the readable objects at a reference end, as a JSON array. No flow uses it at
    /// present (the kernel cuts the page before it leaves out what cannot be read, and tells no
    /// end of the list); it stays because the trait mirrors the kernel's connection.
    fn ends(&self, id: &str, end: &str, offset: u32, limit: u32) -> Result<String, String>;
    /// Operations of an order (JSON array), applied at once in the open order; answers
    /// `{local name: id, "conflicts": […]}`. A failure aborts the whole order.
    fn order(&self, ops: &str) -> Result<String, String>;
    /// A handle acting as a carrier of this module.
    fn impersonate(&self, carrier: &str) -> Result<Self, String>;
    /// The rooms of this module in the tenant as `{path: id}`.
    fn rooms(&self) -> Result<String, String>;
    /// The bytes of an object's content.
    fn content(&self, id: &str) -> Result<Vec<u8>, String>;
    /// The modules the kernel has loaded, with `active` and `color`.
    fn modules(&self) -> Result<String, String>;
    /// Whether this handle's identity may do `art` (`read`, `history`, …) on object `id` now;
    /// `fallback` only for `create@…`.
    fn may(&self, id: &str, art: &str, fallback: Option<&str>) -> Result<bool, String>;
    /// The settings of the person who made the request, for this module.
    fn person_settings(&self) -> Result<String, String>;
}
