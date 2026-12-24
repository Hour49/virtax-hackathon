//! What the comparison of page and data recordings has to do (`README.md`, spec 05 "Four-way check").
#![cfg(test)]

mod evidence;
mod hostile;
#[path = "../../../pages/tests/pages/hostile_pages.rs"]
mod hostile_pages;
mod no_page;
mod operations;
mod pages;
mod results;
mod support;
