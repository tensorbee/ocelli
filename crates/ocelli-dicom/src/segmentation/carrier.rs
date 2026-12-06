//! Static input views for the owning and indexed SEG entry points.

use std::{slice, str};

use dicom_core::{DicomValue, PrimitiveValue, Tag, VR};
use dicom_object::{InMemDicomObject, StandardDataDictionary, mem::InMemElement};

use super::{BinarySegError, Budget, Charsets, SEGMENT_LABEL, one_text};
use crate::parse::overlay;

pub(super) trait Item<'a>: Copy {
    const CHARGE_PACKED: bool;
    type Field: Field<'a, Items = Self::Items, Bits = Self::Bits>;
    type Items: Clone + ExactSizeIterator<Item = Self>;
    type Bits: PackedData;
    type Labels;

    fn get(self, tag: Tag) -> Option<Self::Field>;

    fn label(
        self,
        charsets: &mut Self::Labels,
        budget: &mut Budget,
    ) -> Result<String, BinarySegError>;
}

pub(super) trait Field<'a>: Copy {
    type Text: Clone + Iterator<Item = &'a str>;
    type Items;
    type Bits;

    fn vr(self) -> VR;
    fn is_empty(self) -> bool;
    fn text(self, tag: Tag, vr: VR) -> Result<Self::Text, BinarySegError>;
    fn words<const N: usize>(self, tag: Tag) -> Result<[u16; N], BinarySegError>;
    fn items(self) -> Option<Self::Items>;
    fn packed(self, bytes_allowed: bool) -> Result<Self::Bits, BinarySegError>;
}

#[derive(Clone, Copy)]
pub(super) struct OwnedItem<'a>(pub(super) &'a InMemDicomObject);

impl<'a> Item<'a> for OwnedItem<'a> {
    const CHARGE_PACKED: bool = true;
    type Field = OwnedField<'a>;
    type Items = OwnedItems<'a>;
    type Bits = OwnedBits<'a>;
    type Labels = ();

    fn get(self, tag: Tag) -> Option<Self::Field> {
        self.0.get(tag).map(OwnedField)
    }

    fn label(self, _: &mut (), budget: &mut Budget) -> Result<String, BinarySegError> {
        budget.copy(one_text(self, SEGMENT_LABEL, VR::LO)?.trim_matches(' '))
    }
}

#[derive(Clone, Copy)]
pub(super) struct BorrowedItem<'a>(
    pub(super) overlay::DataSet<'a>,
    pub(super) overlay::ByteOrder,
);

impl<'a> Item<'a> for BorrowedItem<'a> {
    const CHARGE_PACKED: bool = false;
    type Field = BorrowedField<'a>;
    type Items = BorrowedItems<'a>;
    type Bits = BorrowedBits<'a>;
    type Labels = Charsets<'a>;

    fn get(self, tag: Tag) -> Option<Self::Field> {
        self.0
            .get(tag)
            .map(|element| BorrowedField(element, self.1))
    }

    fn label(
        self,
        charsets: &mut Charsets<'a>,
        budget: &mut Budget,
    ) -> Result<String, BinarySegError> {
        let element = self
            .0
            .get(SEGMENT_LABEL)
            .ok_or(BinarySegError::Attribute(SEGMENT_LABEL))?;
        charsets.copy_label(element, budget)
    }
}

#[derive(Clone, Copy)]
pub(super) struct OwnedField<'a>(&'a InMemElement<StandardDataDictionary>);

impl<'a> Field<'a> for OwnedField<'a> {
    type Text = OwnedText<'a>;
    type Items = OwnedItems<'a>;
    type Bits = OwnedBits<'a>;

    fn vr(self) -> VR {
        self.0.vr()
    }

    fn is_empty(self) -> bool {
        matches!(self.0.value(), DicomValue::Primitive(PrimitiveValue::Empty))
    }

    fn text(self, tag: Tag, vr: VR) -> Result<Self::Text, BinarySegError> {
        if self.vr() != vr || self.is_empty() {
            return Err(BinarySegError::Attribute(tag));
        }
        match self.0.value() {
            DicomValue::Primitive(PrimitiveValue::Str(value)) => {
                Ok(OwnedText(slice::from_ref(value).iter()))
            }
            DicomValue::Primitive(PrimitiveValue::Strs(values)) => Ok(OwnedText(values.iter())),
            _ => Err(BinarySegError::Attribute(tag)),
        }
    }

    fn words<const N: usize>(self, tag: Tag) -> Result<[u16; N], BinarySegError> {
        match (self.vr(), self.0.value()) {
            (VR::US, DicomValue::Primitive(PrimitiveValue::U16(values))) => values
                .as_slice()
                .try_into()
                .map_err(|_| BinarySegError::Attribute(tag)),
            _ => Err(BinarySegError::Attribute(tag)),
        }
    }

    fn items(self) -> Option<Self::Items> {
        match (self.vr(), self.0.value()) {
            (VR::SQ, DicomValue::Sequence(items)) => Some(OwnedItems(items.items().iter())),
            _ => None,
        }
    }

    fn packed(self, bytes_allowed: bool) -> Result<Self::Bits, BinarySegError> {
        match (self.vr(), self.0.value()) {
            (VR::OB, DicomValue::Primitive(PrimitiveValue::U8(bytes))) if bytes_allowed => {
                Ok(OwnedBits::Bytes(bytes))
            }
            (VR::OW, DicomValue::Primitive(PrimitiveValue::U16(words))) => {
                Ok(OwnedBits::Words(words))
            }
            _ => Err(BinarySegError::PixelData),
        }
    }
}

#[derive(Clone)]
pub(super) struct OwnedText<'a>(slice::Iter<'a, String>);

impl<'a> Iterator for OwnedText<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(String::as_str)
    }
}

#[derive(Clone, Copy)]
pub(super) struct BorrowedField<'a>(overlay::Element<'a>, overlay::ByteOrder);

impl<'a> Field<'a> for BorrowedField<'a> {
    type Text = str::Split<'a, char>;
    type Items = BorrowedItems<'a>;
    type Bits = BorrowedBits<'a>;

    fn vr(self) -> VR {
        self.0.vr()
    }

    fn is_empty(self) -> bool {
        self.0.declared_length() == Some(0)
    }

    fn text(self, tag: Tag, vr: VR) -> Result<Self::Text, BinarySegError> {
        let failure = BinarySegError::Attribute(tag);
        if self.vr() != vr || self.is_empty() {
            return Err(failure);
        }
        let raw = self.0.value().ok_or(failure)?;
        let text = str::from_utf8(raw).map_err(|_| BinarySegError::Attribute(tag))?;
        Ok(text.split('\\'))
    }

    fn words<const N: usize>(self, tag: Tag) -> Result<[u16; N], BinarySegError> {
        let failure = BinarySegError::Attribute(tag);
        if self.vr() != VR::US {
            return Err(failure);
        }
        let bytes = self.0.value().ok_or(failure)?;
        let mut lanes = bytes.chunks_exact(2);
        if lanes.len() != N || !lanes.remainder().is_empty() {
            return Err(BinarySegError::Attribute(tag));
        }
        let mut words = [0; N];
        for (word, lane) in words.iter_mut().zip(&mut lanes) {
            *word = self.1.u16(lane).ok_or(BinarySegError::Attribute(tag))?;
        }
        Ok(words)
    }

    fn items(self) -> Option<Self::Items> {
        self.0.items().map(|items| BorrowedItems(items, self.1))
    }

    fn packed(self, bytes_allowed: bool) -> Result<Self::Bits, BinarySegError> {
        let bytes = self
            .0
            .value()
            .filter(|bytes| !bytes.is_empty())
            .ok_or(BinarySegError::PixelData)?;
        match self.vr() {
            VR::OB if bytes_allowed => Ok(BorrowedBits { bytes, words: None }),
            VR::OW if bytes.len().is_multiple_of(2) => Ok(BorrowedBits {
                bytes,
                words: Some(self.1),
            }),
            _ => Err(BinarySegError::PixelData),
        }
    }
}

#[derive(Clone)]
pub(super) struct OwnedItems<'a>(slice::Iter<'a, InMemDicomObject>);

impl<'a> Iterator for OwnedItems<'a> {
    type Item = OwnedItem<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(OwnedItem)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for OwnedItems<'_> {}

#[derive(Clone)]
pub(super) struct BorrowedItems<'a>(overlay::Items<'a>, overlay::ByteOrder);

impl<'a> Iterator for BorrowedItems<'a> {
    type Item = BorrowedItem<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|item| BorrowedItem(item, self.1))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for BorrowedItems<'_> {}

/// Native frames are contiguous, least significant bit first within a lane.
pub(super) trait PackedData: Copy {
    fn byte_len(self) -> Result<usize, BinarySegError>;
    fn bit(self, index: usize) -> Option<bool>;
    fn zero_tail(self, bytes: usize) -> bool;

    fn validate(self, bits: usize) -> Result<(), BinarySegError> {
        let bytes = bits.div_ceil(8);
        let even = bytes.checked_add(bytes % 2).ok_or(BinarySegError::Budget)?;
        let len = self.byte_len()?;
        // Skip required value padding and accept only zero excess padding.
        if len < even || !len.is_multiple_of(2) || !self.zero_tail(even) {
            return Err(BinarySegError::PixelLength);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(super) enum OwnedBits<'a> {
    Bytes(&'a [u8]),
    Words(&'a [u16]),
}

impl PackedData for OwnedBits<'_> {
    fn byte_len(self) -> Result<usize, BinarySegError> {
        match self {
            Self::Bytes(bytes) => Ok(bytes.len()),
            Self::Words(words) => words.len().checked_mul(2).ok_or(BinarySegError::Budget),
        }
    }

    fn bit(self, index: usize) -> Option<bool> {
        match self {
            Self::Bytes(bytes) => byte_bit(bytes, index),
            Self::Words(words) => words
                .get(index / 16)
                .map(|&word| (word >> (index % 16)) & 1 != 0),
        }
    }

    fn zero_tail(self, bytes: usize) -> bool {
        match self {
            Self::Bytes(values) => zero_byte_tail(values, bytes),
            Self::Words(values) => values
                .get(bytes / 2..)
                .is_some_and(|pad| pad.iter().all(|&word| word == 0)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct BorrowedBits<'a> {
    bytes: &'a [u8],
    words: Option<overlay::ByteOrder>,
}

impl PackedData for BorrowedBits<'_> {
    fn byte_len(self) -> Result<usize, BinarySegError> {
        Ok(self.bytes.len())
    }

    fn bit(self, index: usize) -> Option<bool> {
        if let Some(order) = self.words {
            let at = index / 16 * 2;
            let word = order.u16(self.bytes.get(at..at.checked_add(2)?)?)?;
            Some((word >> (index % 16)) & 1 != 0)
        } else {
            byte_bit(self.bytes, index)
        }
    }

    fn zero_tail(self, bytes: usize) -> bool {
        zero_byte_tail(self.bytes, bytes)
    }
}

fn byte_bit(bytes: &[u8], index: usize) -> Option<bool> {
    bytes
        .get(index / 8)
        .map(|&byte| (byte >> (index % 8)) & 1 != 0)
}

fn zero_byte_tail(value: &[u8], bytes: usize) -> bool {
    value
        .get(bytes..)
        .is_some_and(|tail| tail.iter().all(|&byte| byte == 0))
}
