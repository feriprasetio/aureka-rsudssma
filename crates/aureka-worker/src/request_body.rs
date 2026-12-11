//! Bounded JSON buffering for Worker requests, independent of transport framing.

pub(crate) struct JsonBody {
    bytes: Vec<u8>,
    declared: Option<usize>,
    limit: usize,
}

impl JsonBody {
    pub(crate) fn new(declared: Option<&str>, limit: usize) -> Result<Self, ()> {
        let declared = declared
            .map(|raw| {
                if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(());
                }
                let len = raw.parse::<usize>().map_err(|_| ())?;
                if !(1..=limit).contains(&len) {
                    return Err(());
                }
                Ok(len)
            })
            .transpose()?;
        Ok(Self {
            bytes: Vec::with_capacity(declared.unwrap_or(0)),
            declared,
            limit,
        })
    }

    pub(crate) fn push(&mut self, chunk: &[u8]) -> Result<(), ()> {
        let bound = self.declared.unwrap_or(self.limit);
        if chunk.len() > bound.saturating_sub(self.bytes.len()) {
            return Err(());
        }
        self.bytes.extend_from_slice(chunk);
        Ok(())
    }

    pub(crate) fn finish<T: serde::de::DeserializeOwned>(self) -> Result<T, ()> {
        if self.bytes.is_empty() || self.declared.is_some_and(|len| self.bytes.len() != len) {
            return Err(());
        }
        serde_json::from_slice(&self.bytes).map_err(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::JsonBody;

    #[test]
    fn reads_unicode_across_chunks_without_length() {
        let input = "\"é\"".as_bytes();
        let mut body = JsonBody::new(None, input.len()).unwrap();
        body.push(&input[..2]).unwrap();
        body.push(&input[2..]).unwrap();
        assert_eq!(body.finish::<String>().unwrap(), "é");
    }

    #[test]
    fn reads_known_length_json() {
        let mut body = JsonBody::new(Some("4"), 8).unwrap();
        body.push(b"tr").unwrap();
        body.push(b"ue").unwrap();
        assert!(body.finish::<bool>().unwrap());
    }

    #[test]
    fn applies_byte_limit_when_length_is_absent() {
        let mut body = JsonBody::new(None, 4).unwrap();
        body.push(b"true").unwrap();
        assert!(body.push(b" ").is_err());
    }

    #[test]
    fn checks_declared_size_and_complete_json() {
        for length in ["", "0", "5", "+4", "4,4"] {
            assert!(JsonBody::new(Some(length), 4).is_err());
        }
        let mut body = JsonBody::new(Some("4"), 4).unwrap();
        body.push(b"1").unwrap();
        assert!(body.finish::<u8>().is_err());
        let mut body = JsonBody::new(None, 4).unwrap();
        body.push(b"{").unwrap();
        assert!(body.finish::<serde_json::Value>().is_err());
        assert!(JsonBody::new(None, 4).unwrap().finish::<bool>().is_err());
    }
}
