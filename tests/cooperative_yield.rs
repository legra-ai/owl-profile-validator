//! Long checks hand control back to the executor even when every input is
//! ready, and their futures stay `Send` for `Send` inputs.

use std::{
    convert::Infallible,
    pin::pin,
    task::{Context, Poll, Waker},
};

use futures_util::stream;
use iri_rfc3987::Iri;
use owl_profile_validator::{ClosureCheck, ReservedDeclarations, check_el_class_expressions};
use owl_structural_model::{Axiom, ClassExpression, OperandSet};

const WIDTH: usize = 2_000;

fn named(index: usize) -> ClassExpression<(), u32> {
    ClassExpression::Named(Iri::parse_owned(format!("urn:C{index}")).unwrap())
}

fn equivalence(width: usize) -> Axiom<(), u32> {
    Axiom::EquivalentClasses {
        classes: OperandSet::try_new((0..width).map(named).collect()).unwrap(),
        annotations: Default::default(),
    }
}

/// Poll a future to completion, counting how often it yielded.
fn drive<F: Future>(future: F) -> (F::Output, usize) {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    let mut yields = 0;
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return (output, yields),
            Poll::Pending => yields += 1,
        }
    }
}

fn assert_send<T: Send>(value: T) -> T {
    value
}

#[test]
fn a_wide_axiom_yields_while_it_is_checked() {
    let axiom = equivalence(WIDTH);
    let (violation, yields) = drive(assert_send(check_el_class_expressions(&axiom)));
    assert!(violation.is_none());
    assert!(yields > 0);
}

#[test]
fn a_scan_yields_even_when_the_stream_is_always_ready() {
    let axioms = vec![equivalence(2); WIDTH];
    let items = stream::iter(axioms.into_iter().map(Ok::<_, Infallible>));
    let (verdict, yields) = drive(ReservedDeclarations::new(WIDTH).scan(items));
    assert_eq!(verdict, Ok(None));
    assert!(yields > 0);
}
