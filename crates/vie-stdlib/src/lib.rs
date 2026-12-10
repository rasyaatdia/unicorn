//! Registry intrinsik pustaka baku yang dilowerkan menjadi instruksi native.
//! Operasi ini tidak berjalan melalui VM atau runtime interpreter.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jenis {
    I32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intrinsik {
    TambahI32,
    KurangI32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signature {
    pub parameter: [Jenis; 2],
    pub hasil: Jenis,
}

impl Intrinsik {
    pub const fn signature(self) -> Signature {
        Signature {
            parameter: [Jenis::I32, Jenis::I32],
            hasil: Jenis::I32,
        }
    }
    /// Semantik bilangan bulat MVP: arithmetic modulo 2^32 (wrapping).
    pub const fn nama_ir(self) -> &'static str {
        match self {
            Self::TambahI32 => "add",
            Self::KurangI32 => "sub",
        }
    }
}

/// Mencari API standard library yang sudah benar-benar disediakan compiler.
pub fn cari(modul: &str, operasi: &str) -> Option<Intrinsik> {
    match (modul, operasi) {
        ("mtk", "tambah") => Some(Intrinsik::TambahI32),
        ("mtk", "kurang") => Some(Intrinsik::KurangI32),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn math_intrinsics_have_i32_contract() {
        assert_eq!(cari("mtk", "tambah").unwrap().signature().hasil, Jenis::I32);
        assert_eq!(cari("mtk", "kurang").unwrap().nama_ir(), "sub");
        assert!(cari("mtk", "akar").is_none());
    }
}
