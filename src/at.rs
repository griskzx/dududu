use core::num::ParseIntError;
use core::str::from_utf8;
use embedded_io_async::{BufRead};
use heapless::{String, Vec};
use constcat::concat_slices;

const CRLF: &[u8] = b"\r\n";
const CR:u8 = b'\r';
const LF:u8 = b'\n';

//串口握手与基础配置
const CHECK_MODEM:&[u8] =concat_slices!([u8]:b"AT",CRLF);
const CLOSE_ECHO:&[u8]  = concat_slices!([u8]:b"ECH0",CRLF);
const ERROR_NUM:&[u8]  = concat_slices!([u8]:b"AT+ERROR=1",CRLF);

//模组与 SIM 卡信息
const SIM_STATUS:&[u8] = concat_slices!([u8]:b"AT+CPIN",CRLF);
const SIM_NUM:&[u8]=concat_slices!([u8]:b"AT+ICCID",CRLF);
const IMEI:&[u8]=concat_slices!([u8]:b"AT+CGSN",CRLF);
const MANUFACTURER:&[u8] = concat_slices!([u8]:b"AT+CGMI",CRLF);
const MODEL:&[u8] = concat_slices!([u8]:b"AT+CGMM",CRLF);
const FW_VERSION:&[u8] = concat_slices!([u8]:b"AT+CGMR",CRLF);

//信号与 4G 驻网状态
/// Signal quality
const SIGNAL_QUALITY:&[u8]=concat_slices!([u8]:b"AT+CSQ",CRLF);
///Network registration status
const NET_STATUS:&[u8]=concat_slices!([u8]:b"AT+CEREG?",CRLF);
/// check network adhere
const NET_ADHERE:&[u8]=concat_slices!([u8]:b"AT+CGATT?",CRLF);
const IP:&[u8] = concat_slices!([u8]:b"AT+CGPADDR",CRLF);


pub struct Modem{
	sim:String<20>,
	imei:String<15>,
}

impl Modem {
	#[inline(always)]
	pub const fn new()->Self{
		Self{
			sim:String::new(),
			imei:String::new(),
		}
	}

	pub fn query<const N:usize>(&mut self,at:AtLineParse<N>){

	}
}

#[derive(Debug,Copy, Clone,Eq, PartialEq)]
pub enum ResponseLine{
	Empty,
	Ok,
	Error(Option<u8>)
}

pub fn parse_str(bytes:&[u8])->Option<&str>{
	from_utf8(bytes).ok().map(str::trim)
}

pub fn parse_line(line:&[u8])->ResponseLine{
	if line.is_empty() { return ResponseLine::Empty }
	if line == b"OK" { return ResponseLine::Ok }
	if let Some(v) = line.strip_prefix(b"+CME ERROR:") {
		if let Some(v) = parse_str(v) {
			return match v.parse::<u8>() {
				Ok(err_num) => { ResponseLine::Error(Some(err_num)) }
				Err(_) => { ResponseLine::Error(None) }
			}
		}
	}
	
	unimplemented!()
}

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
	// #[optimize(speed)]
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
				CR  => continue,
				LF  => {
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

	// ///开启速度优化
	// #[optimize(speed)]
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