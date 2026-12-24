use heapless::Vec;

pub enum Error{

}


#[derive(Debug,Clone,Copy,Eq, PartialEq)]
pub enum Status<'a>{
	Collecting,
	Discarding,
	Complete(&'a [u8]),
}

pub struct AtLineParse<const N:usize>{
	buf:Vec<u8,N>
}

impl <const N:usize>AtLineParse<N> {
	#[inline(always)]
	pub const fn new()->Self{
		Self{
			buf:Vec::new()
		}
	}

	pub fn feed(&mut self,bytes:&[u8])->Status<'_>{
		for &byte in bytes {
			match byte {
				b'\r' => continue,
				b'\n' => {return Status::Complete(self.buf.as_slice())}
				_ => {
					if self.buf.push(byte).is_err() {
						self.buf.clear();
						return Status::Discarding;
					}
				}
			}
		}
		Status::Collecting
	}

	pub fn parse(&mut self,bytes:&[u8])->Result<&[u8],Error>{
		unimplemented!()
	}
}

#[cfg(test)]
mod tests{
	use super::*;
	#[test]
	fn test_feed(){
		let mut at = AtLineParse::<20>::new();
		assert_eq!(Status::Complete(b"hello world!"),at.feed(b"hello world!\r\n"));
	}
}