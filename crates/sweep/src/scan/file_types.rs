//! Sorts files into broad types (images, video, code, ...) by their extension.
//! The treemap colors and the legend use these types.

use std::ffi::OsStr;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Code,
    App,
    Data,
    Other,
}

impl FileType {
    /// Every type, in the order the legend shows them.
    pub const ALL: [FileType; 9] = [
        FileType::Image,
        FileType::Video,
        FileType::Audio,
        FileType::Document,
        FileType::Archive,
        FileType::Code,
        FileType::App,
        FileType::Data,
        FileType::Other,
    ];

    /// Position of this type in `ALL` (handy for per-type totals).
    pub fn index(self) -> usize {
        self as usize
    }

    /// Guesses the type of a file from its name.
    pub fn from_name(name: &OsStr) -> FileType {
        let Some(ext) = Path::new(name).extension() else {
            return FileType::Other;
        };
        let ext = ext.to_string_lossy().to_ascii_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "gif" | "heic" | "heif" | "webp" | "bmp" | "tif" | "tiff"
            | "svg" | "ico" | "icns" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "orf" | "rw2"
            | "psd" | "avif" | "jxl" | "exr" | "hdr" | "tga" | "xcf" | "sketch" | "fig" => {
                FileType::Image
            }
            "mp4" | "mov" | "m4v" | "mkv" | "avi" | "wmv" | "webm" | "flv" | "mpg" | "mpeg"
            | "3gp" | "braw" | "r3d" | "mxf" | "mts" | "m2ts" | "vob" | "insv" => FileType::Video,
            "mp3" | "m4a" | "aac" | "wav" | "flac" | "aiff" | "aif" | "ogg" | "opus" | "wma"
            | "caf" | "mid" | "midi" | "logicx" | "band" | "exs" | "nki" | "ncw" => FileType::Audio,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pages" | "numbers"
            | "key" | "odt" | "ods" | "odp" | "rtf" | "txt" | "md" | "epub" | "tex" | "ttf"
            | "otf" | "ttc" | "woff" | "woff2" => FileType::Document,
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" | "zst" | "lz4" | "xip"
            | "sit" | "sitx" | "cab" | "lzma" | "br" | "cpgz" => FileType::Archive,
            "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "pyc" | "rb" | "go"
            | "java" | "class" | "kt" | "swift" | "c" | "h" | "cc" | "cpp" | "hpp" | "m" | "mm"
            | "cs" | "php" | "sh" | "zsh" | "html" | "css" | "scss" | "vue" | "svelte" | "lua"
            | "dart" | "map" | "d" | "rmeta" | "swiftmodule" | "pcm" | "ipynb" => FileType::Code,
            "app" | "exe" | "dll" | "so" | "dylib" | "a" | "o" | "rlib" | "dmg" | "pkg" | "msi"
            | "deb" | "rpm" | "iso" | "img" | "jar" | "wasm" | "node" | "raw" | "vmdk" | "vdi"
            | "qcow2" | "vhd" | "vhdx" | "sparseimage" | "sparsebundle" | "car" | "asar"
            | "pak" | "framework" | "bundle" | "kext" | "appex" | "ipa" | "apk" | "aab" => {
                FileType::App
            }
            "json" | "xml" | "csv" | "yaml" | "yml" | "toml" | "db" | "sqlite" | "sqlite3"
            | "log" | "plist" | "dat" | "bin" | "cache" | "parquet" | "jsonl" | "ndjson"
            | "ldb" | "sst" | "wal" | "shm" | "journal" | "idx" | "pack" | "realm" | "h5"
            | "npy" | "npz" | "pt" | "pth" | "ckpt" | "safetensors" | "gguf" | "onnx"
            | "tflite" | "mlmodel" | "arrow" | "feather" | "dump" | "bak" | "tmp" => FileType::Data,
            _ => FileType::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_common_extensions() {
        assert_eq!(
            FileType::from_name(OsStr::new("photo.JPG")),
            FileType::Image
        );
        assert_eq!(
            FileType::from_name(OsStr::new("movie.mov")),
            FileType::Video
        );
        assert_eq!(FileType::from_name(OsStr::new("main.rs")), FileType::Code);
        assert_eq!(
            FileType::from_name(OsStr::new("backup.tar.gz")),
            FileType::Archive
        );
        assert_eq!(FileType::from_name(OsStr::new("README")), FileType::Other);
        assert_eq!(FileType::from_name(OsStr::new(".bashrc")), FileType::Other);
    }

    #[test]
    fn recognizes_the_big_files_of_developers_and_macs() {
        let cases = [
            ("Docker.raw", FileType::App),
            ("disk.vmdk", FileType::App),
            ("Ubuntu.qcow2", FileType::App),
            ("Assets.car", FileType::App),
            ("model.safetensors", FileType::Data),
            ("llama.gguf", FileType::Data),
            ("pack-1a2b.pack", FileType::Data),
            ("chrome.ldb", FileType::Data),
            ("A001.braw", FileType::Video),
            ("talk.mts", FileType::Video),
            ("Inter.ttf", FileType::Document),
            ("lib.pyc", FileType::Code),
            ("Xcode_16.xip", FileType::Archive),
        ];
        for (name, expected) in cases {
            assert_eq!(FileType::from_name(OsStr::new(name)), expected, "{name}");
        }
    }

    #[test]
    fn index_matches_position_in_all() {
        for (i, t) in FileType::ALL.iter().enumerate() {
            assert_eq!(t.index(), i);
        }
    }
}
