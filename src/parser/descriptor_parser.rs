//! Parse HID report descriptor (hidreport) and build field map.

use crate::parser::classifier::SignalKind;
use crate::parser::usage_pages;
use hidreport::Report;
use std::collections::HashMap;

/// Parsed HID descriptor: input report layout and signal list.
#[derive(Debug, Default, Clone)]
pub struct ParsedDescriptor {
    pub raw_bytes: Vec<u8>,
    pub input_report_byte_length: usize,
    pub signals: Vec<ParsedSignal>,
    pub report_id: Option<u8>,
}

#[derive(Debug, Clone)]
pub struct ParsedSignal {
    pub usage_page: u16,
    pub usage: u16,
    pub kind: SignalKind,
    pub bit_offset: u16,
    pub bit_size: u16,
    pub logical_min: i32,
    pub logical_max: i32,
    pub report_index: usize,
}

/// Single input report layout (for runtime extraction).
#[derive(Debug, Default, Clone)]
pub struct ParsedReport {
    pub report_id: u8,
    pub fields: HashMap<String, (u16, u16)>,
}

impl ParsedDescriptor {
    pub fn from_bytes(bytes: &[u8], input_report_len: usize) -> Result<Self, hidreport::ParserError> {
        let desc = hidreport::ReportDescriptor::try_from(bytes)?;
        let mut signals = Vec::new();
        for (report_index, report) in desc.input_reports().iter().enumerate() {
            for field in report.fields() {
                let (usage_page, usage) = field
                    .collections()
                    .first()
                    .and_then(|c| c.usages().first())
                    .map(|u| {
                        let raw: u32 = (*u).into();
                        ((raw >> 16) as u16, (raw & 0xFFFF) as u16)
                    })
                    .unwrap_or((0, 0));
                let kind = classify_usage(usage_page, usage);
                let bits = field.bits();
                let bit_offset = bits.start as u16;
                let bit_size = (bits.end - bits.start) as u16;
                signals.push(ParsedSignal {
                    usage_page,
                    usage,
                    kind,
                    bit_offset,
                    bit_size,
                    logical_min: 0,
                    logical_max: 0,
                    report_index,
                });
            }
        }
        Ok(ParsedDescriptor {
            raw_bytes: bytes.to_vec(),
            input_report_byte_length: input_report_len,
            signals,
            report_id: None,
        })
    }
}

fn classify_usage(usage_page: u16, usage: u16) -> SignalKind {
    use crate::parser::usage_pages::UsagePageKind;
    match usage_pages::classify_usage_page(usage_page) {
        UsagePageKind::Button => SignalKind::Button,
        UsagePageKind::GenericDesktop => match usage {
            0x30..=0x36 => SignalKind::Axis,
            0x39 => SignalKind::HatSwitch,
            _ => SignalKind::Unknown,
        },
        UsagePageKind::Digitizer => SignalKind::Digitizer,
        UsagePageKind::Sensor => SignalKind::Sensor,
        _ => SignalKind::Unknown,
    }
}
