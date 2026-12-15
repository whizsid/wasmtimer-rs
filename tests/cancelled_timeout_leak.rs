//! Real-time timer test. Kept in its own binary so it does not share the
//! paused clock.

use std::time::Duration;

use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

#[cfg(browser)]
wasm_bindgen_test_configure!(run_in_browser);

/// Resolves after `duration` through the JS `setTimeout`, so the deadline does
/// not depend on the timer under test.
#[cfg(feature = "tokio")]
fn js_set_timeout_delay(duration: Duration) -> wasm_bindgen_futures::JsFuture {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let set_timeout: js_sys::Function =
            js_sys::Reflect::get(&js_sys::global(), &"setTimeout".into())
                .unwrap()
                .into();
        set_timeout
            .call2(
                &wasm_bindgen::JsValue::UNDEFINED,
                &resolve,
                &(duration.as_millis() as f64).into(),
            )
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise)
}

/// A long sleep stays pending while short sleeps run one after another.
///
/// Each short sleep clears the armed `setTimeout`. The cleared callback used to
/// stay allocated with its clone of the timer `Arc`, so the count climbed past
/// 20 and scheduling stopped.
#[cfg(feature = "tokio")]
#[wasm_bindgen_test]
async fn sequential_short_sleeps_keep_firing_while_long_sleep_is_pending() {
    use futures::future::{select, Either};
    use wasmtimer::tokio::sleep;

    let short = Duration::from_millis(10);
    let long = Duration::from_secs(50);
    // Well past the `Arc::strong_count > 20` bailout.
    const SHORT_SLEEPS: usize = 50;

    let long_sleep = sleep(long);

    let short_sleeps = Box::pin(async {
        for _ in 0..SHORT_SLEEPS {
            sleep(short).await;
        }
    });
    let deadline = js_set_timeout_delay(Duration::from_secs(10));

    if let Either::Right(_) = select(short_sleeps, deadline).await {
        panic!("{SHORT_SLEEPS} short sleeps in a row did not finish within 10 s");
    }
    assert!(
        !long_sleep.is_elapsed(),
        "the long sleep fired while the short ones were running"
    );
}
