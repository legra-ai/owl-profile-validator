//! Drive closure checks over in-memory fixtures as asynchronous streams.

use std::convert::Infallible;

use futures_util::stream;
use owl_profile_validator::ClosureCheck;

/// Scan `items` in order as a stream that cannot fail.
pub async fn scan<I: Clone, C: ClosureCheck<I>>(
    check: C,
    items: &[I],
) -> Result<Option<C::Violation>, C::Error> {
    check
        .scan(stream::iter(items.iter().cloned().map(Ok::<_, Infallible>)))
        .await
        .map_err(|error| error.into_check_error())
}
