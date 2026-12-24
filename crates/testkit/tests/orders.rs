//! The tool that plays every order.
#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use yours_testkit::orders::{Turns, in_every_order};
use yours_testkit::run;

/// Two people take two turns each: that can happen in six ways.
#[test]
fn every_order_is_played() {
    let seen = RefCell::new(Vec::new());
    in_every_order(|order| {
        let turns = Turns::default();
        turns.hold(true);
        let person = async |name: &str| {
            turns.turn(format!("{name}1")).await;
            turns.turn(format!("{name}2")).await;
        };
        let mut people: Vec<Option<Pin<Box<dyn Future<Output = ()>>>>> =
            vec![Some(Box::pin(person("a"))), Some(Box::pin(person("b")))];
        let people = RefCell::new(&mut people);
        let settle = async |_: bool| {
            let mut context = Context::from_waker(Waker::noop());
            for person in people.borrow_mut().iter_mut() {
                let is_done = person.as_mut().map(|one| one.as_mut().poll(&mut context));
                if is_done == Some(Poll::Ready(())) {
                    *person = None;
                }
            }
        };
        let is_over = || people.borrow().iter().all(Option::is_none);
        run(order.play(&turns, is_over, settle));
        seen.borrow_mut().push(order.log().join(" "));
    });
    let mut seen = seen.into_inner();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 6, "{seen:?}");
}

#[test]
fn whoever_is_cancelled_leaves_the_line() {
    let turns = Turns::default();
    run(turns.turn("nobody holds it back"));
    turns.hold(true);
    let mut context = Context::from_waker(Waker::noop());
    {
        let mut waits = Box::pin(turns.turn("a"));
        assert_eq!(waits.as_mut().poll(&mut context), Poll::Pending);
        assert_eq!(turns.waiting(), ["a"]);
    }
    assert!(turns.waiting().is_empty());
    let mut waits = Box::pin(turns.turn("b"));
    assert_eq!(waits.as_mut().poll(&mut context), Poll::Pending);
    turns.hold(false);
    assert_eq!(waits.as_mut().poll(&mut context), Poll::Ready(()));
}
