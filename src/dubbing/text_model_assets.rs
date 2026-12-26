// Only local Transformers weights and tokenizer data. Each repository is pinned by revision.
macro_rules! text_model {
    ($repo:literal, $rev:literal, $(($file:literal, $size:literal, $sha:literal)),+ $(,)?) => {
        &[$(Model {
            name: $file,
            url: concat!("https://huggingface.co/", $repo, "/resolve/", $rev, "/", $file),
            bytes: $size,
            sha256: $sha,
        }),+]
    };
}

const HY15_18B: &[Model] = text_model!(
    "tencent/HY-MT1.5-1.8B", "dbad03788f49709801014c95d481a514c272ca52",
    ("chat_template.jinja", 654, "b7491ec0e9c869dfce20f2176758099bf248d979dd05530ede99deb21698acee"),
    ("config.json", 1_342, "a1788df3224420f43ed1a424ad58bfacc34f689b0e477ce69d1298fa6d26292b"),
    ("generation_config.json", 221, "3586ba4829d9769b89523523cb562f2e894c519274f8a0e9b970287a0b1388a9"),
    ("model.safetensors", 4_077_072_784, "07736f560253d8c991616060fb2d855420957c268fa7d32fa8593df2f83b21ab"),
    ("special_tokens_map.json", 488, "bb9f59990034dae326581b9c62471523975417869f78a244b7ae2ce8cbb085eb"),
    ("tokenizer.json", 9_527_287, "b475bbef1b0b2fd57dcb865332b546475bd1ede2deb3bb91bafd0c047a8a530a"),
    ("tokenizer_config.json", 165_815, "53bd8581b601a8ee9caefeb988207de50b3fc0b733295bdf5ad68dec4cc0b07c"),
);

const HY15_7B: &[Model] = text_model!(
    "tencent/HY-MT1.5-7B", "397085d46158ad0b437ffd74228499e8c2a35c76",
    ("chat_template.jinja", 662, "788ac16c5d7bfefc28655928ad524c8f378a44cb24d24fb125d6a5859b167677"),
    ("config.json", 1_349, "fde831b202d5e43429c43a425d9d3d139e9453502a2dd84f64e362fa0dac983a"),
    ("generation_config.json", 217, "f786ed6734246caf78549360455c8bd56f6a8dae891a8e276235edb4a02bef47"),
    ("model-00001-of-00004.safetensors", 4_975_949_856, "0207b3e619236ada2eaf6812dd1bf6b6551a721981e394c59dd7c6bc139ab448"),
    ("model-00002-of-00004.safetensors", 4_934_107_400, "0043e9dc37f7c7ade2b3b73085a6487986a84d71ad09701dcdafaaf3d65e8cb5"),
    ("model-00003-of-00004.safetensors", 4_890_769_816, "3d15a59c3f92444cab2ab84a646eb4d5eb8c7fe91889a43d42e6a83bf1663221"),
    ("model-00004-of-00004.safetensors", 1_258_295_152, "52f4f5e72cc7aef004a76d76b0e3f349cf02f524a8d52f3b6b92f3adacdac777"),
    ("model.safetensors.index.json", 29_790, "9a4db7eb987515b0e4a7a29c3f3aa52f6db1e4bff98dc604ff490342f92cff26"),
    ("special_tokens_map.json", 431, "c6571f2ee67c36fa93d7f688ee6fd43f5b84784e895f3e6a4eb8c2657379758e"),
    ("tokenizer.json", 16_388_221, "4185389a69284fdd3ebf737c6120bbeee36cbed9763151fa5bac5986a39e05d4"),
    ("tokenizer_config.json", 37_763, "1fffdb809549222938f4a732645dd984c7c0b2973d592c2d01e05425274317da"),
);

const MBART_50: &[Model] = text_model!(
    "facebook/mbart-large-50-many-to-many-mmt", "e30b6cb8eb0d43a0b73cab73c7676b9863223a30",
    ("config.json", 1_429, "71d11a7ecb68a5823078844af5ec27a025967f2e877abf3f841118aae65eaeaf"),
    ("generation_config.json", 261, "04bbe13d2de85371b4eeb6d272061f0b24b8280abd8edb29efa5e6f502431647"),
    ("model.safetensors", 2_444_578_688, "10ef2c7b94d92f301d64ed29825ed05cb5374f347d8db7755de5474295e07ff7"),
    ("sentencepiece.bpe.model", 5_069_051, "cfc8146abe2a0488e9e2a0c56de7952f7c11ab059eca145a0a727afce0db2865"),
    ("special_tokens_map.json", 649, "252f62012da61fb490a6e0d2fd22fc24f84efcc3af9ef654a4504f6873e4ed56"),
    ("tokenizer_config.json", 529, "46e34f80b4063a3608cfb6dc4033047d8f8ffc451ad1f36dce2ce77fe66686f2"),
);

const HY2_18B: &[Model] = text_model!(
    "tencent/HY-MT2-1.8B", "2518b5470cae9c6752518a7b2d2cdbebcde2e622",
    ("chat_template.jinja", 654, "b7491ec0e9c869dfce20f2176758099bf248d979dd05530ede99deb21698acee"),
    ("config.json", 1_348, "da40c514cc74a5748a2e591b1b95fca4b7e94de05349abe4ea4164a82641de1a"),
    ("generation_config.json", 221, "0e28667f1cb4c7b880b9223b2d87978f88e79ed7ae037de1021f826c18d4ed6f"),
    ("model.safetensors", 4_077_072_784, "29e9117a44c79f81857613601968ff482d8a23c2d6736a1710bba9e5ca4762e5"),
    ("special_tokens_map.json", 488, "bb9f59990034dae326581b9c62471523975417869f78a244b7ae2ce8cbb085eb"),
    ("tokenizer.json", 9_527_287, "b475bbef1b0b2fd57dcb865332b546475bd1ede2deb3bb91bafd0c047a8a530a"),
    ("tokenizer_config.json", 165_815, "53bd8581b601a8ee9caefeb988207de50b3fc0b733295bdf5ad68dec4cc0b07c"),
);

const QWEN3_4B: &[Model] = text_model!(
    "Qwen/Qwen3-4B-Instruct-2507", "cdbee75f17c01a7cc42f958dc650907174af0554",
    ("config.json", 727, "5beea1a4a34c62782bfb2f911c606741a3bab8f92d80a118fa053c28af12e8ba"),
    ("generation_config.json", 238, "835fffe355c9438e7a25be099b3fccaa98350b83451f9fd2d99512e74f1ade48"),
    ("merges.txt", 1_671_839, "599bab54075088774b1733fde865d5bd747cbcc7a547c5bc12610e874e26f5e3"),
    ("model-00001-of-00003.safetensors", 3_957_900_840, "75311d91bb08cf0b882913da464a1e722a31fb44db35208663487efb7a3d8ed6"),
    ("model-00002-of-00003.safetensors", 3_987_450_520, "0b48adbb1f60e901153d91907ba11ce63bd4b8b584482e730f48808d055dfba1"),
    ("model-00003-of-00003.safetensors", 99_630_640, "7dd39ccca5e4de123c74c14af44c9bf2eb75df33b4614382af0134528e060d5d"),
    ("model.safetensors.index.json", 32_819, "d6c42883a895dfef5b0080ed2116a1bcd764f558406b98923d675978a1abf29c"),
    ("tokenizer.json", 11_422_654, "aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4"),
    ("tokenizer_config.json", 9_377, "a62ff0a2472a0fa1b8eaabcb57c59b58afa42a22831dc141400b6e0cf2b65ce3"),
    ("vocab.json", 2_776_833, "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910"),
);

const QWEN3_8B: &[Model] = text_model!(
    "Qwen/Qwen3-8B", "b968826d9c46dd6066d109eabc6255188de91218",
    ("config.json", 728, "f7c4eadfbbf522470667b797a3c89be2524832d2d599797248dc304fff447c30"),
    ("generation_config.json", 239, "2325da0f15bb848e018c5ae071b7943332e9f871d6b60e2ed22ca97d4cb993d2"),
    ("merges.txt", 1_671_853, "8831e4f1a044471340f7c0a83d7bd71306a5b867e95fd870f74d0c5308a904d5"),
    ("model-00001-of-00005.safetensors", 3_996_250_744, "31d6a825ae35f11fb85b195b4c42c146c051e446433125a215336abdf95cbf5f"),
    ("model-00002-of-00005.safetensors", 3_993_160_032, "5991236cea6fe21f3d43cab0f0e84448734fbbe0789816202989f2ddc9d18282"),
    ("model-00003-of-00005.safetensors", 3_959_604_768, "c5185c4794be2d8a9784d5753c9922db38df478ce11f9ed0b415b7304d896836"),
    ("model-00004-of-00005.safetensors", 3_187_841_392, "b5ee7de71fbf17db3d5704e0c8f2bc7d005ca9e1d7ca2aeb19827b0cfcaa917a"),
    ("model-00005-of-00005.safetensors", 1_244_659_840, "20c2d6366ab85c90786ccdd829cd2b9e7d30ef3b2ebbb998280e7e4014b542ff"),
    ("model.safetensors.index.json", 32_878, "f9fdbcb91c23971c13ec5d5f2573d2349e8f61f2f049371ec699281748fdb1bc"),
    ("tokenizer.json", 11_422_654, "aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4"),
    ("tokenizer_config.json", 9_732, "d5d09f07b48c3086c508b30d1c9114bd1189145b74e982a265350c923acd8101"),
    ("vocab.json", 2_776_833, "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910"),
);

const HY2_7B: &[Model] = text_model!(
    "tencent/HY-MT2-7B", "125aa8a93ef1467be31637a92d434fe3fb78e15f",
    ("chat_template.jinja", 662, "788ac16c5d7bfefc28655928ad524c8f378a44cb24d24fb125d6a5859b167677"),
    ("config.json", 1_349, "42ed02c39f281192535511c94be1a86a93cedca5a995ab4ad886cd36955602c0"),
    ("generation_config.json", 217, "56cd0974cae79f49ecaec4a02936bcabed2a4c8d8b6a780bf4a94ccbf344a78b"),
    ("model-00001-of-00004.safetensors", 4_949_503_392, "eb51c57590920e9fe28116d26fdf4dd7945951849faabb3788dfafeef0bcfdc0"),
    ("model-00002-of-00004.safetensors", 4_967_588_264, "ecdbc6cab7125d31f19ad540afc235b856bd6691679853b594b33d79e5eb3285"),
    ("model-00003-of-00004.safetensors", 4_925_662_096, "1286f0a1d50f61e397211153d4d188ad67ef77733cf24557cd097d28f3119d97"),
    ("model-00004-of-00004.safetensors", 1_216_368_504, "596bcdd619fddb7e5ef3ad8764b083f214556638c70fd81105cca96700b9fbb6"),
    ("model.safetensors.index.json", 29_790, "f2b678f7a99a0b9471252cebed0a60dfb570bf71a6f4d6c478b7553471ac29c8"),
    ("special_tokens_map.json", 431, "c6571f2ee67c36fa93d7f688ee6fd43f5b84784e895f3e6a4eb8c2657379758e"),
    ("tokenizer.json", 16_388_221, "4185389a69284fdd3ebf737c6120bbeee36cbed9763151fa5bac5986a39e05d4"),
    ("tokenizer_config.json", 37_763, "1fffdb809549222938f4a732645dd984c7c0b2973d592c2d01e05425274317da"),
);

const RIVA_4B: &[Model] = text_model!(
    "nvidia/Riva-Translate-4B-Instruct-v2", "040d958b128018ff0bed2542a7b51005e9ea563c",
    ("chat_template.jinja", 5_512, "44ff345241be02576c74a434f45cac495854abdd3fa542a574976dfa4b5cc173"),
    ("config.json", 660, "7262a2cf3e6d45be9ab5bff9f295d10073798e43045121a41e457e30851d6dcd"),
    ("model-00001-of-00002.safetensors", 4_973_636_752, "47e2481acecf6408ed29f7f04413c85ce0f00674eb7cc1c1b582df70f58e17dd"),
    ("model-00002-of-00002.safetensors", 3_385_808_608, "e3b4a67f52365e624804cae66b3855a4182431c48e45629b0435882e28d04101"),
    ("model.safetensors.index.json", 25_377, "25f864b884403003a6d9fc02e334ccd43d0c4bb7446dd615d2e5b0a9908f8bdd"),
    ("special_tokens_map.json", 437, "4452b845ab9ca2afa863f59f1411a959e8a32bb4334e264b0e71d5d17dd4dcb9"),
    ("tokenizer.json", 17_078_292, "b0240ce510f08e6c2041724e9043e33be9d251d1e4a4d94eb68cd47b954b61d2"),
    ("tokenizer_config.json", 183_080, "26ab1e654158b484c413919acfb6ff0480b2dfdc7b2ad6e05f8216f010a9e6c3"),
);

const TOWER_7B: &[Model] = text_model!(
    "Unbabel/TowerInstruct-7B-v0.2", "a240dfd3a0990c859ecfd4671e0ba9b923c04a43",
    ("added_tokens.json", 142, "19af6125cd578a0f8e1e7436a78105f61388716a791b1bfe415e615a38c833b7"),
    ("config.json", 678, "a692513da45e50e20530e528f6bba7849a4a794627c67cab9972718ba1a8b2a9"),
    ("generation_config.json", 136, "1e66ef7564334c4e0a64ae1d31116620778ddeef4d59d00949ee67e077aa4712"),
    ("model-00001-of-00006.safetensors", 4_840_511_104, "eb0652d1c1922e7c97e9f3937d2490690524f5be8380264b73e8acafc73bbea4"),
    ("model-00002-of-00006.safetensors", 4_857_206_856, "4fc90c7b88c0be1ca9f7a914e7a4a06a8be39f886692837781c6bc5532717a59"),
    ("model-00003-of-00006.safetensors", 4_857_206_904, "65fba10f624374a996f726f2cfced1b6ef882759d665da7d4c9382dcf5f0f575"),
    ("model-00004-of-00006.safetensors", 4_857_206_904, "b64dcc203ca11ed242c5c9bbb92ba7f2f91c125e0cf0259637b509f1d78922e9"),
    ("model-00005-of-00006.safetensors", 4_857_206_904, "a902db7293698958a3e9200411a5980827c56f29dfa3b35872c8a0ee1f4fdf43"),
    ("model-00006-of-00006.safetensors", 2_684_586_800, "36301df45fc3578b4f07825679f12373ffea3ede09d30d7c1469c62743a031db"),
    ("model.safetensors.index.json", 23_950, "5480b588cd84e6cb29c9842008e9cae840806b50ec543850b69219354c858fde"),
    ("special_tokens_map.json", 974, "a62ae079898784be42754c3176430eb63ef6056a9c2f66b1f8ead77c757ccbbc"),
    ("tokenizer.json", 1_844_048, "363a8dace481f2a8005b502e471478ac8f20c57148bde682c318af6e89e8b653"),
    ("tokenizer.model", 499_723, "9e556afd44213b6bd1be2b850ebbbd98f5481437a8021afaf58ee7fb1818d347"),
    ("tokenizer_config.json", 2_434, "2852d8371039decbb721de13b912e0fe7c429ca16942fc88c539c709b9b0f029"),
);

const TRI_18B: &[Model] = text_model!(
    "trillionlabs/Tri-1.8B-Translation", "7f64c04dbd69381a8c240a8afa7e6b51ddcd661e",
    ("chat_template.jinja", 291, "58c1a1f04baa7adaeaba1f90267c3d57d9396f0c1f0129bdde9e76d3c6784af7"),
    ("config.json", 684, "d59a94512bd9c851506ba3ddacf9d1c7141b40b0a3e251a05e445e8c67384c5d"),
    ("generation_config.json", 145, "edbc67f52d6fb4ab95008cb15f46c65d6f1e1cdec6694dca25664f1a3c365123"),
    ("model-00001-of-00002.safetensors", 4_988_415_544, "1ca27b62daf912d913441da45c8fe803239a13d8b25a9597662ab128eb99ea6c"),
    ("model-00002-of-00002.safetensors", 2_249_316_424, "b0e84910fc03c71d9cbaef088b3bbcc56dce5c6705e42c81f3b2348e6bf272ea"),
    ("model.safetensors.index.json", 18_784, "e966f888ac1d413bf83d91beeef482a95c0df211a309894e6648dd559ce8262c"),
    ("special_tokens_map.json", 4_143, "60a2a7db2c81f254e6ae01fd7b0c32f228b24d78d9c2d31a42cdd90f9a6cb354"),
    ("tokenizer.json", 9_890_784, "2bad4b40d13112b8da5f7d7836b838c61b92352edae5f070e189433e1eeaa68d"),
    ("tokenizer_config.json", 28_239, "a5cb7b6dd09c3d5ef7b5f98ac0975029f9ecc51e13fa69e546d29be27eb64d69"),
);
