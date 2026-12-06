//! Chat 首页的领域模块。

mod backend;
mod catalog;
mod history;
mod inference;
mod model;
mod page;
mod preference;
mod selector;
mod state;

#[cfg(test)]
mod tests;

pub use page::ChatHome;
