use embedded_io_async::{BufRead};
use heapless::Vec;

const CRLF: &[u8] = b"\r\n";
const CR:u8 = b'\r';
const LF:u8 = b'\n';

#[derive(Debug, Eq, PartialEq, Copy, Clone)]
pub enum Error<E>{
	///外设错误
	Io(E),
	///其他错误
	Eof,
}

impl<E> From<E> for Error<E>{
	fn from(value: E) -> Self {
		Error::Io(value)
	}
}

#[derive(Debug,Clone,Copy,Eq, PartialEq)]
enum Status{
	Collecting,
	Discarding,
	Complete,
}

pub struct AtLineParse<const N:usize>{
	buf:Vec<u8,N>,
	overflow:bool,
}

impl <const N:usize>AtLineParse<N> {
	#[inline(always)]
	pub const fn new()->Self{
		Self{
			buf:Vec::new(),
			overflow:false,
		}
	}

	#[inline(always)]
	fn line(&mut self)->&[u8]{
		self.buf.as_slice()
	}

	/// usize 返回代表feed喂养进度
	#[optimize(speed)]
	 fn feed(&mut self,bytes:&[u8])->(Status,usize){
		for (index,&byte) in bytes.iter().enumerate() {
			if self.overflow {
				//空转 byte直到再次遇见\n
				if byte == b'\n' {
					self.overflow = false;
				}
				continue;
			}
			match byte {
				CR => continue,
				LF => {
					return (Status::Complete,index+1);
				}
				_ => {
					if self.buf.push(byte).is_err() {
						self.overflow=true;
						self.buf.clear();
						return (Status::Discarding,index+1);
					}
				}
			}
		}
		(Status::Collecting,bytes.len())
	}

	///开启速度优化
	#[optimize(speed)]
	pub async fn parse<R:BufRead>(&mut self, rx:&mut R) ->Result<&[u8],Error<R::Error>>{
		//清理缓冲区杂数据
		self.clear();
		loop {
			let chunk = rx.fill_buf().await?;
			// 流结束
			if chunk.is_empty() { return Err(Error::Eof); }
			let (status,len) =self.feed(chunk);
			match status {
				Status::Complete => {
					rx.consume(len);
					return Ok(self.line())
				}
				_ =>{
					rx.consume(len);
					continue
				}
			}
		}
	}

	pub fn clear(&mut self){
		self.overflow=false;
		self.buf.clear()
	}
}

#[cfg(test)]
mod tests{
	use super::*;
	use crate::test_utils::block_on;

	use embedded_io_async::{ErrorType, Read};

	struct ChunkedReader<'a> {
		data: &'a [u8],
		step: usize,
	}

	impl ErrorType for ChunkedReader<'_> {
		type Error = core::convert::Infallible;
	}

	impl Read for ChunkedReader<'_> {
		async fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
			self.data.read(buf).await
		}
	}

	impl BufRead for ChunkedReader<'_> {
		async fn fill_buf(&mut self) -> Result<&[u8], Self::Error> {
			let end = self.data.len().min(self.step);
			Ok(&self.data[..end])
		}

		fn consume(&mut self, amt: usize) {
			self.data = &self.data[amt..];
		}
	}
	#[test]
	fn test_parse_basic(){
		let mut at = AtLineParse::<16>::new();
		let mut rx: &[u8] = b"OK\r\n+EVT:1\r\n";
		assert_eq!(block_on(at.parse(&mut rx)),Ok(b"OK".as_slice()));
		assert_eq!(block_on(at.parse(&mut rx)), Ok(b"+EVT:1".as_slice()));
		assert_eq!(block_on(at.parse(&mut rx)), Err(Error::Eof));
	}
}