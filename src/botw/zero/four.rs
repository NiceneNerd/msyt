use super::Control0;
use crate::{
    Result,
    botw::{Control, RawControl, SubControl},
};

use msbt::Header;

use anyhow::Context;

use serde::{Deserialize, Serialize};

use std::io::{Cursor, Write};

#[derive(Debug, Deserialize, Serialize, PartialEq, Clone)]
pub struct Control0_4 {
    field_1: u16,
}

impl SubControl for Control0_4 {
    fn marker(&self) -> u16 {
        4
    }

    fn parse(header: &Header, reader: &mut Cursor<&[u8]>) -> Result<Control> {
        Ok(Control::Raw(RawControl::Zero(Control0::Four(Control0_4 {
            field_1: header
                .endianness()
                .read_u16(reader)
                .with_context(|| "could not read field_1")?,
        }))))
    }

    fn write(&self, header: &Header, writer: &mut dyn Write) -> Result<()> {
        header
            .endianness()
            .write_u16(writer, self.field_1)
            .with_context(|| "could not write field 1")?;

        Ok(())
    }
}
