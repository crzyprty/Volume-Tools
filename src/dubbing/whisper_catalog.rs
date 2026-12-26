// GGML model files from the pinned whisper.cpp release. Keep persisted
// identifiers independent of list order, including the original four IDs.
macro_rules! whisper_catalog {
    ($( $id:ident, $file:literal, $size:literal, $sha:literal, $label:literal, $detail:literal; )+) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        pub enum Asr { #[default] Auto, Qwen, QwenLarge, OmniLarge, Cohere, ParakeetV3, Omni, Sense, Moonshine, Parakeet, FastConformer, Zipformer, Dolphin, Citrinet, $( $id, )+ }

        impl Asr {
            pub const MENU: &'static [(Self,&'static str,&'static str)] = &[
                (Self::Auto,"Auto","Hardware-based selection"),
                (Self::Qwen,"Qwen3-ASR 0.6B","1.88 GB · GPU · Whisper backup"),
                (Self::QwenLarge,"Qwen3-ASR 1.7B","4.70 GB · GPU · Whisper backup"),
                (Self::OmniLarge, OMNI_LARGE.label, OMNI_LARGE.details),
                (Self::Cohere, COHERE.label, COHERE.details),
                (Self::ParakeetV3, PARAKEET_V3.label, PARAKEET_V3.details),
                (Self::Omni, OMNI.label, OMNI.details),
                (Self::Sense, SENSE.label, SENSE.details),
                (Self::Moonshine, MOONSHINE.label, MOONSHINE.details),
                (Self::Parakeet, PARAKEET.label, PARAKEET.details),
                (Self::FastConformer, FASTCONFORMER.label, FASTCONFORMER.details),
                (Self::Zipformer, ZIPFORMER.label, ZIPFORMER.details),
                (Self::Dolphin, DOLPHIN.label, DOLPHIN.details),
                (Self::Citrinet, CITRINET.label, CITRINET.details),
                $( (Self::$id,concat!("Whisper ",$label),$detail), )+
            ];
            fn whisper(self) -> Option<&'static Model> {
                Some(match self {
                    Self::Auto => preferred(),
                    Self::Qwen | Self::QwenLarge => &SMALL_Q5,
                    $( Self::$id => &Model {
                        name:$file,bytes:$size,sha256:$sha,
                        url:concat!("https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/",$file),
                    }, )+
                    _ => return None,
                })
            }
            pub(super) fn english_only(self) -> bool {
                self.archive().map_or_else(|| !matches!(self,Self::Auto|Self::Qwen) && self.whisper().is_some_and(|m| m.name.contains(".en")), |p| p.languages=="en")
            }
        }
        fn whisper_label(file:&str) -> Option<&'static str> {
            match file { $( $file => Some(concat!("Whisper ",$label)), )+ _ => None }
        }
    }
}
whisper_catalog! {
    TinyQ5, "ggml-tiny-q5_1.bin", 32152673, "818710568da3ca15689e31a743197b520007872ff9576237bda97bd1b469c3d7", "Tiny Q5", "32 MB · Multilingual · Light";
    TinyQ8, "ggml-tiny-q8_0.bin", 43537433, "c2085835d3f50733e2ff6e4b41ae8a2b8d8110461e18821b09a15c40c42d1cca", "Tiny Q8", "44 MB · Multilingual · Light";
    Tiny, "ggml-tiny.bin", 77691713, "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21", "Tiny", "78 MB · Multilingual · Light";
    BaseQ5, "ggml-base-q5_1.bin", 59707625, "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898", "Base Q5", "60 MB · Multilingual · Light";
    BaseQ8, "ggml-base-q8_0.bin", 81768585, "c577b9a86e7e048a0b7eada054f4dd79a56bbfa911fbdacf900ac5b567cbb7d9", "Base Q8", "82 MB · Multilingual · Light";
    Base, "ggml-base.bin", 147951465, "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe", "Base", "148 MB · Multilingual · Light";
    Small, "ggml-small-q5_1.bin", 190085487, "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb", "Small Q5", "190 MB · Multilingual · Medium";
    SmallQ8, "ggml-small-q8_0.bin", 264464607, "49c8fb02b65e6049d5fa6c04f81f53b867b5ec9540406812c643f177317f779f", "Small Q8", "264 MB · Multilingual · Medium";
    SmallFull, "ggml-small.bin", 487601967, "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b", "Small", "488 MB · Multilingual · Medium";
    MediumQ5, "ggml-medium-q5_0.bin", 539212467, "19fea4b380c3a618ec4723c3eef2eb785ffba0d0538cf43f8f235e7b3b34220f", "Medium Q5", "539 MB · Multilingual · Medium";
    MediumQ8, "ggml-medium-q8_0.bin", 823369779, "42a1ffcbe4167d224232443396968db4d02d4e8e87e213d3ee2e03095dea6502", "Medium Q8", "823 MB · Multilingual · Heavy";
    Medium, "ggml-medium.bin", 1533763059, "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208", "Medium", "1.53 GB · Multilingual · Heavy";
    Turbo, "ggml-large-v3-turbo-q5_0.bin", 574041195, "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2", "Large v3 Turbo Q5", "574 MB · Multilingual · Medium";
    LargeV3TurboQ8, "ggml-large-v3-turbo-q8_0.bin", 874188075, "317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1", "Large v3 Turbo Q8", "874 MB · Multilingual · Heavy";
    LargeV3Turbo, "ggml-large-v3-turbo.bin", 1624555275, "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69", "Large v3 Turbo", "1.62 GB · Multilingual · Heavy";
    LargeV3Q5, "ggml-large-v3-q5_0.bin", 1081140203, "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1", "Large v3 Q5", "1.08 GB · Multilingual · Heavy";
    LargeV3, "ggml-large-v3.bin", 3095033483, "64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2", "Large v3", "3.10 GB · Multilingual · Heavy";
    LargeV2Q5, "ggml-large-v2-q5_0.bin", 1080732091, "3a214837221e4530dbc1fe8d734f302af393eb30bd0ed046042ebf4baf70f6f2", "Large v2 Q5", "1.08 GB · Multilingual · Heavy";
    LargeV2Q8, "ggml-large-v2-q8_0.bin", 1656129691, "fef54e6d898246a65c8285bfa83bd1807e27fadf54d5d4e81754c47634737e8c", "Large v2 Q8", "1.66 GB · Multilingual · Heavy";
    LargeV2, "ggml-large-v2.bin", 3094623691, "9a423fe4d40c82774b6af34115b8b935f34152246eb19e80e376071d3f999487", "Large v2", "3.09 GB · Multilingual · Heavy";
    LargeV1, "ggml-large-v1.bin", 3094623691, "7d99f41a10525d0206bddadd86760181fa920438b6b33237e3118ff6c83bb53d", "Large v1", "3.09 GB · Multilingual · Heavy";
    TinyEnQ5, "ggml-tiny.en-q5_1.bin", 32166155, "c77c5766f1cef09b6b7d47f21b546cbddd4157886b3b5d6d4f709e91e66c7c2b", "Tiny EN Q5", "32 MB · English only · Light";
    TinyEnQ8, "ggml-tiny.en-q8_0.bin", 43550795, "5bc2b3860aa151a4c6e7bb095e1fcce7cf12c7b020ca08dcec0c6d018bb7dd94", "Tiny EN Q8", "44 MB · English only · Light";
    TinyEn, "ggml-tiny.en.bin", 77704715, "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f", "Tiny EN", "78 MB · English only · Light";
    BaseEnQ5, "ggml-base.en-q5_1.bin", 59721011, "4baf70dd0d7c4247ba2b81fafd9c01005ac77c2f9ef064e00dcf195d0e2fdd2f", "Base EN Q5", "60 MB · English only · Light";
    BaseEnQ8, "ggml-base.en-q8_0.bin", 81781811, "a4d4a0768075e13cfd7e19df3ae2dbc4a68d37d36a7dad45e8410c9a34f8c87e", "Base EN Q8", "82 MB · English only · Light";
    BaseEn, "ggml-base.en.bin", 147964211, "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002", "Base EN", "148 MB · English only · Light";
    SmallEnQ5, "ggml-small.en-q5_1.bin", 190098681, "bfdff4894dcb76bbf647d56263ea2a96645423f1669176f4844a1bf8e478ad30", "Small EN Q5", "190 MB · English only · Medium";
    SmallEnQ8, "ggml-small.en-q8_0.bin", 264477561, "67a179f608ea6114bd3fdb9060e762b588a3fb3bd00c4387971be4d177958067", "Small EN Q8", "264 MB · English only · Medium";
    SmallEn, "ggml-small.en.bin", 487614201, "c6138d6d58ecc8322097e0f987c32f1be8bb0a18532a3f88f734d1bbf9c41e5d", "Small EN", "488 MB · English only · Medium";
    MediumEnQ5, "ggml-medium.en-q5_0.bin", 539225533, "76733e26ad8fe1c7a5bf7531a9d41917b2adc0f20f2e4f5531688a8c6cd88eb0", "Medium EN Q5", "539 MB · English only · Medium";
    MediumEnQ8, "ggml-medium.en-q8_0.bin", 823382461, "43fa2cd084de5a04399a896a9a7a786064e221365c01700cea4666005218f11c", "Medium EN Q8", "823 MB · English only · Heavy";
    MediumEn, "ggml-medium.en.bin", 1533774781, "cc37e93478338ec7700281a7ac30a10128929eb8f427dda2e865faa8f6da4356", "Medium EN", "1.53 GB · English only · Heavy";
}
