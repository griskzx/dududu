#![no_std]

pub mod at;

pub fn add(left: u64, right: u64) -> u64 {
    left + right
}


#[cfg(test)]
pub(crate) mod test_utils{
	use core::pin::pin;
	use core::task::{Context, Poll, Waker};

	pub(crate) fn block_on<F:Future>(fut:F)->F::Output{
		let mut fut = pin!(fut);
		let mut cx =Context::from_waker(Waker::noop());
		match fut.as_mut().poll(&mut cx) {
			Poll::Ready(out) => {out}
			Poll::Pending => {panic!("mock reader unexpectedly pended")}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
    #[test]
    fn it_works() {
        let result = add(2, 2);
        assert_eq!(result, 4);
    }
}
