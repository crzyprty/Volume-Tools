// Pinned sherpa-onnx release assets. The package ID is independent of menu order.
const OMNI_LARGE: Archive = Archive {
    label: "Omnilingual CTC 1B v2",
    details: "1,600+ langs · 787 MB",
    languages: "*",
    files: &[
        (
            "model.int8.onnx",
            1032239439,
            "8af72da192fc2c8567c328d4f8059bdf47f182a0369077893c295ef39740c637",
        ),
        (
            "tokens.txt",
            90630,
            "7d99997ef207ff14c2cfe825f2aa037528ea250113cc3c6392bfe49326884ba6",
        ),
    ],
    folder: "sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05",
    file: "model.int8.onnx",
    download: Model {
        name: "sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05.tar.bz2",
        bytes: 787296506,
        sha256: "f4deae6e6cbf4ca785b89eaa3836156581208bf977ea2e6d7ae84d7efcfc3a40",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-omnilingual-asr-1600-languages-1B-ctc-v2-int8-2026-02-05.tar.bz2",
    },
};
const PARAKEET_V3: Archive = Archive {
    label: "Parakeet TDT 0.6B v3",
    details: "25 languages · 488 MB",
    languages: "bg hr cs da nl en et fi fr de el hu it lv lt mt pl pt ro sk sl es sv ru uk",
    files: &[
        (
            "decoder.int8.onnx",
            11845274,
            "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
        ),
        (
            "encoder.int8.onnx",
            42455691,
            "d3b34b1c10a55f1346d8d7d9ab20e162ecda65dc128c3eb46cc80580d5e126ec",
        ),
        (
            "encoder.int8.weights",
            610897920,
            "20ae5418d9d0a91e0ebe711d1c308dc01b63995aa7e46da42ab2b4e53106e98f",
        ),
        (
            "joiner.int8.onnx",
            6355277,
            "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
        ),
        (
            "tokens.txt",
            93939,
            "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
        ),
    ],
    folder: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8",
    file: "encoder.int8.onnx",
    download: Model {
        name: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2",
        bytes: 488140948,
        sha256: "45894326b0394a80b928be7f80dad937e94275acd0ebbd8de356c95f4d539f9d",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2",
    },
};
const COHERE: Archive = Archive {
    label: "Cohere Transcribe",
    details: "14 languages · 1.70 GB",
    languages: "ar de el en es fr it ja ko nl pl pt vi zh",
    files: &[
        (
            "decoder.int8.onnx",
            153250705,
            "8372ca6c8ff4db8b916ca3592f5c757a715e691b9edec751ba19b29fc854baf9",
        ),
        (
            "encoder.int8.onnx",
            3090822,
            "cf704f8cfa90e3f0a76f9ffc05998bdf00ba9ae983192c14a85a3a5eb008b367",
        ),
        (
            "encoder.int8.onnx.data",
            2731503072,
            "bcf1b7148c8518ae52df1ad2d2fc2b4e89261ea23e6c874eef1d9f55bcbaa4a3",
        ),
        (
            "tokens.txt",
            207437,
            "013ede043ae2480e3a9205cc34550d9686100cc682bacc90f702facdfbb93035",
        ),
    ],
    folder: "sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01",
    file: "encoder.int8.onnx",
    download: Model {
        name: "sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01.tar.bz2",
        bytes: 1699791751,
        sha256: "bd582588d50685a795dcd2807ab77e11361b8312d96c53884682def45ab4206d",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-cohere-transcribe-14-lang-int8-2026-04-01.tar.bz2",
    },
};
const OMNI: Archive = Archive {
    label: "Omnilingual CTC 300M v2",
    details: "Multilingual · 292 MB",
    languages: "*",
    files: &[
        (
            "model.int8.onnx",
            365841453,
            "e3042b2f3b3ef0af2211bf99d2b4bf94a21f5ac0e9898827e7dd6d003a860e91",
        ),
        (
            "tokens.txt",
            90630,
            "7d99997ef207ff14c2cfe825f2aa037528ea250113cc3c6392bfe49326884ba6",
        ),
    ],
    folder: "sherpa-onnx-omnilingual-asr-1600-languages-300M-ctc-v2-int8-2026-02-05",
    file: "model.int8.onnx",
    download: Model {
        name: "sherpa-onnx-omnilingual-asr-1600-languages-300M-ctc-v2-int8-2026-02-05.tar.bz2",
        bytes: 292313120,
        sha256: "951b32409aade32bd525310bb39e9666773ba3fc611a39e817f620936d76c631",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-omnilingual-asr-1600-languages-300M-ctc-v2-int8-2026-02-05.tar.bz2",
    },
};
const SENSE: Archive = Archive {
    label: "SenseVoice",
    details: "ZH EN JA KO · 166 MB",
    languages: "zh en ja ko",
    files: &[
        (
            "model.int8.onnx",
            237115547,
            "12ca1a2ae7ecf3e0019ef2822307ee0b5cadc9196569e379b4c4026f8205276d",
        ),
        (
            "tokens.txt",
            315894,
            "f449eb28dc567533d7fa59be34e2abca8784f771850c78a47fb731a31429a1dc",
        ),
    ],
    folder: "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09",
    file: "model.int8.onnx",
    download: Model {
        name: "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2",
        bytes: 165783878,
        sha256: "7305f7905bfcf77fa0b39388a313f3da35c68d971661a65475b56fb2162c8e63",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2",
    },
};
const MOONSHINE: Archive = Archive {
    label: "Moonshine Tiny",
    details: "EN · 30 MB",
    languages: "en",
    files: &[
        (
            "decoder_model_merged.ort",
            30412256,
            "cf524c4862d36e9e5ab032eddc73637efd822d70e868ac575cf1a46e1e4708a0",
        ),
        (
            "encoder_model.ort",
            13281600,
            "94e90a4654fc45cdfedb77c4c08e1739f48862998e58fada384b25118134f221",
        ),
        (
            "tokens.txt",
            549350,
            "2870d843e14c1e187bf1913a521562a63b53933814bd7f2145120468f494a049",
        ),
    ],
    folder: "sherpa-onnx-moonshine-tiny-en-quantized-2026-02-27",
    file: "encoder_model.ort",
    download: Model {
        name: "sherpa-onnx-moonshine-tiny-en-quantized-2026-02-27.tar.bz2",
        bytes: 29858559,
        sha256: "9ec31b342d8fa3240c3b81b8f82e1cf7e3ac467c93ca5a999b741d5887164f8d",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-moonshine-tiny-en-quantized-2026-02-27.tar.bz2",
    },
};
const PARAKEET: Archive = Archive {
    label: "Parakeet 110M",
    details: "EN · 104 MB",
    languages: "en",
    files: &[
        (
            "model.int8.onnx",
            131652171,
            "9177a9146cf32ee0cc8152276ef95116f312018d316be37ccf57f7efea81fc1a",
        ),
        (
            "tokens.txt",
            9953,
            "450e56bd2f036fe5b6aa821865838cc5aa9d8b0106134ce9a9ba0664abe6cd10",
        ),
    ],
    folder: "sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000-int8",
    file: "model.int8.onnx",
    download: Model {
        name: "sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000-int8.tar.bz2",
        bytes: 104337827,
        sha256: "17f945007b52ccd8b7200ffc7c5652e9e8e961dfdf479cefcabd06cf5703630b",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000-int8.tar.bz2",
    },
};
const FASTCONFORMER: Archive = Archive {
    label: "FastConformer",
    details: "EN DE ES FR · 103 MB",
    languages: "en de es fr",
    files: &[
        (
            "model.int8.onnx",
            132445228,
            "85451f03e004d607f86f4d6291ca55a8ca984d7e32dedc828cebe7fe61447511",
        ),
        (
            "tokens.txt",
            24057,
            "29effa220ddd8fcae96d2d6c78c2e24de4cd9dfaa4ceb86d54dc3d22259c1f93",
        ),
    ],
    folder: "sherpa-onnx-nemo-fast-conformer-ctc-en-de-es-fr-14288-int8",
    file: "model.int8.onnx",
    download: Model {
        name: "sherpa-onnx-nemo-fast-conformer-ctc-en-de-es-fr-14288-int8.tar.bz2",
        bytes: 102875642,
        sha256: "ea7434ecff117272a70b8a60b70cfc2f04b9b07553aa0ecb91065b69c7b91ec5",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-fast-conformer-ctc-en-de-es-fr-14288-int8.tar.bz2",
    },
};
const ZIPFORMER: Archive = Archive {
    label: "Zipformer CTC",
    details: "EN · 383 MB",
    languages: "en",
    files: &[
        (
            "model.int8.onnx",
            70239299,
            "dc67cb957de8685201fe6a2858fe9f82ed8c8b5799742fbec564bc0889b57be8",
        ),
        (
            "tokens.txt",
            5048,
            "49e3c2646595fd907228b3c6787069658f67b17377c60aeb8619c4551b2316fb",
        ),
    ],
    folder: "sherpa-onnx-zipformer-ctc-en-2023-10-02",
    file: "model.int8.onnx",
    download: Model {
        name: "sherpa-onnx-zipformer-ctc-en-2023-10-02.tar.bz2",
        bytes: 383165059,
        sha256: "8e695f9e6609f82d826742f71bbb6c4693950abdb5f06f6938a1dbaa0dcdb60e",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-zipformer-ctc-en-2023-10-02.tar.bz2",
    },
};
const DOLPHIN: Archive = Archive {
    label: "Dolphin Base",
    details: "ZH RU JA KO TH VI MS ID · 81 MB",
    languages: "zh ru ja ko th vi ms id",
    files: &[
        (
            "model.int8.onnx",
            103729802,
            "a3aa46c97f3f60f135ff949793cb05fabe7a0b3c484dc2e3cc699d354ee11b76",
        ),
        (
            "tokens.txt",
            504662,
            "c3788261a51df1899ea4b210b552cd42139204de72c0ad60f6cebb199078872e",
        ),
    ],
    folder: "sherpa-onnx-dolphin-base-ctc-multi-lang-int8-2025-04-02",
    file: "model.int8.onnx",
    download: Model {
        name: "sherpa-onnx-dolphin-base-ctc-multi-lang-int8-2025-04-02.tar.bz2",
        bytes: 80671385,
        sha256: "6f23da2303c3c2e5fa6445c450fa2a7133cd57e3da070ae5f97ab9e0dfbb4a54",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-dolphin-base-ctc-multi-lang-int8-2025-04-02.tar.bz2",
    },
};
const CITRINET: Archive = Archive {
    label: "Citrinet 512",
    details: "EN · 164 MB",
    languages: "en",
    files: &[
        (
            "model.int8.onnx",
            38048112,
            "fc42a69b0c113c3188a15487652b10564584255dbcb093b3d543334c898af1eb",
        ),
        (
            "tokens.txt",
            11022,
            "59871033644250362d7321788f7f2c4d7ed0fa07a8cdc32b997b941e5f51bb4f",
        ),
    ],
    folder: "sherpa-onnx-nemo-ctc-en-citrinet-512",
    file: "model.int8.onnx",
    download: Model {
        name: "sherpa-onnx-nemo-ctc-en-citrinet-512.tar.bz2",
        bytes: 164307491,
        sha256: "0ba4744971a1b74cdfd6a611bf6912d7bbc3d5ae174c4b5bbd84ea3d2c19bfd1",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-ctc-en-citrinet-512.tar.bz2",
    },
};
const DFKI: Archive = Archive {
    label: "DFKI · TR",
    details: "Piper · TR · 21 MB",
    languages: "tr",
    files: &[
        (
            "tokens.txt",
            921,
            "87c8ef66eae5473ed0cc0366b3964c736ca6c5f676c979522ea31234e47430b9",
        ),
        (
            "tr_TR-dfki-medium.onnx",
            18681779,
            "86902a09b024453380a84da9becbd15651ccfb8452eff6c264de482c7664d6d3",
        ),
    ],
    folder: "vits-piper-tr_TR-dfki-medium-int8",
    file: "tr_TR-dfki-medium.onnx",
    download: Model {
        name: "vits-piper-tr_TR-dfki-medium-int8.tar.bz2",
        bytes: 21135582,
        sha256: "6cda7bc029b7d5549a80439c51beb4c40c42df4b4614f01a8c61deb2fc859aa2",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-tr_TR-dfki-medium-int8.tar.bz2",
    },
};
const FAHRETTIN: Archive = Archive {
    label: "Fahrettin · TR",
    details: "Piper · TR · 21 MB",
    languages: "tr",
    files: &[
        (
            "tokens.txt",
            954,
            "620e1aecf1a68fea3ba5850d137b0138fa2037c9b372dad13b95a2a215d0849a",
        ),
        (
            "tr_TR-fahrettin-medium.onnx",
            18579718,
            "7b8af89696d2bdc689f12b26fd1574b9642274ded46cc5c6664470b64bec7de6",
        ),
    ],
    folder: "vits-piper-tr_TR-fahrettin-medium-int8",
    file: "tr_TR-fahrettin-medium.onnx",
    download: Model {
        name: "vits-piper-tr_TR-fahrettin-medium-int8.tar.bz2",
        bytes: 21118817,
        sha256: "9897e4da7f26be2bd03dc920d9c698634060832cbdb18b7d2908728db1465089",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-tr_TR-fahrettin-medium-int8.tar.bz2",
    },
};
const FETTAH: Archive = Archive {
    label: "Fettah · TR",
    details: "Piper · TR · 21 MB",
    languages: "tr",
    files: &[
        (
            "tokens.txt",
            921,
            "87c8ef66eae5473ed0cc0366b3964c736ca6c5f676c979522ea31234e47430b9",
        ),
        (
            "tr_TR-fettah-medium.onnx",
            18681748,
            "523e3f89c0faaca7971b61189de83ec779ebe5f50ea797e73e73c7a8ba8b3ade",
        ),
    ],
    folder: "vits-piper-tr_TR-fettah-medium-int8",
    file: "tr_TR-fettah-medium.onnx",
    download: Model {
        name: "vits-piper-tr_TR-fettah-medium-int8.tar.bz2",
        bytes: 21186168,
        sha256: "4374bfdabb88ada0f3edf9bd46eacf1c5391a8a93bdce364196495891e5bc323",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-tr_TR-fettah-medium-int8.tar.bz2",
    },
};
const LESSAC: Archive = Archive {
    label: "Lessac · EN",
    details: "Piper · EN · 21 MB",
    languages: "en",
    files: &[
        (
            "en_US-lessac-medium.onnx",
            18579713,
            "96a843df9c4da007e0fc224816cc6020fdc3482b47cb2684b8aab11fec8385ca",
        ),
        (
            "tokens.txt",
            921,
            "87c8ef66eae5473ed0cc0366b3964c736ca6c5f676c979522ea31234e47430b9",
        ),
    ],
    folder: "vits-piper-en_US-lessac-medium-int8",
    file: "en_US-lessac-medium.onnx",
    download: Model {
        name: "vits-piper-en_US-lessac-medium-int8.tar.bz2",
        bytes: 20969179,
        sha256: "f1c6d0295cf16087b05f80fdca5b44daca5cd78e2c425d419a42ba34929805f9",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-lessac-medium-int8.tar.bz2",
    },
};
const THORSTEN: Archive = Archive {
    label: "Thorsten · DE",
    details: "Piper · DE · 21 MB",
    languages: "de",
    files: &[
        (
            "de_DE-thorsten-medium.onnx",
            18579705,
            "27de87dd2c2ab15ae281a064d64e1482f917c78c89bb636a0a1dea14b4dc3e09",
        ),
        (
            "tokens.txt",
            907,
            "2619c1a9de1bcf928162f40c583caf39368cfd6b2340c7bcad51dc634411ec36",
        ),
    ],
    folder: "vits-piper-de_DE-thorsten-medium-int8",
    file: "de_DE-thorsten-medium.onnx",
    download: Model {
        name: "vits-piper-de_DE-thorsten-medium-int8.tar.bz2",
        bytes: 20949833,
        sha256: "07e240b7b9c1fc9211d5a69512f8cbe11b3286c2ed79c15c076ac6ed427fdf13",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-de_DE-thorsten-medium-int8.tar.bz2",
    },
};
const SIWIS: Archive = Archive {
    label: "Siwis · FR",
    details: "Piper · FR · 21 MB",
    languages: "fr",
    files: &[
        (
            "fr_FR-siwis-medium.onnx",
            18579718,
            "ac51a90dca3b6e8e601524ba7d5a6f9827449ad2a81802b64bee6d834d3af83b",
        ),
        (
            "tokens.txt",
            921,
            "87c8ef66eae5473ed0cc0366b3964c736ca6c5f676c979522ea31234e47430b9",
        ),
    ],
    folder: "vits-piper-fr_FR-siwis-medium-int8",
    file: "fr_FR-siwis-medium.onnx",
    download: Model {
        name: "vits-piper-fr_FR-siwis-medium-int8.tar.bz2",
        bytes: 20914888,
        sha256: "3909cff9b3cfd4820c66aa13bf554315c82e34899c161f0b446ece372bc4b5ec",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-fr_FR-siwis-medium-int8.tar.bz2",
    },
};
const DAVEFX: Archive = Archive {
    label: "Davefx · ES",
    details: "Piper · ES · 21 MB",
    languages: "es",
    files: &[
        (
            "es_ES-davefx-medium.onnx",
            18579718,
            "5bcc8b713aca175a262c793454b46082d457054a1cbdc3d18590e0a7cb5cca5a",
        ),
        (
            "tokens.txt",
            907,
            "2619c1a9de1bcf928162f40c583caf39368cfd6b2340c7bcad51dc634411ec36",
        ),
    ],
    folder: "vits-piper-es_ES-davefx-medium-int8",
    file: "es_ES-davefx-medium.onnx",
    download: Model {
        name: "vits-piper-es_ES-davefx-medium-int8.tar.bz2",
        bytes: 21171632,
        sha256: "8bb8ac1cefb727caec9bd9c6c3185c673c8b42c53bd29bb25d5a7715dac37125",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-es_ES-davefx-medium-int8.tar.bz2",
    },
};
const PAOLA: Archive = Archive {
    label: "Paola · IT",
    details: "Piper · IT · 21 MB",
    languages: "it",
    files: &[
        ("it_IT-paola-medium.onnx", 18584292, "5b600d7ad2db980f77a520c3498bcdfc208c0cb6471558d1639a6eb4e1a01be6"),
        ("tokens.txt", 921, "95064d2a5d6b029c6710f9c83062a4401cbcee9678e419f381ca3b18a690983d"),
    ],
    folder: "vits-piper-it_IT-paola-medium-int8",
    file: "it_IT-paola-medium.onnx",
    download: Model {
        name: "vits-piper-it_IT-paola-medium-int8.tar.bz2",
        bytes: 21143212,
        sha256: "2b975ed305391c056944a4dde67ee754dd824099503a860295bb4c1d724662d8",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-it_IT-paola-medium-int8.tar.bz2",
    },
};
const IRINA: Archive = Archive {
    label: "Irina · RU",
    details: "Piper · RU · 21 MB",
    languages: "ru",
    files: &[
        (
            "ru_RU-irina-medium.onnx",
            18579710,
            "024e07e0c2d3bacde9ebbb1b0801642662a07fe769b0899471b0a44a62c70bae",
        ),
        (
            "tokens.txt",
            899,
            "da19d3f9a439574f66c072baafced1d1c79f42d8c5981619ea9274a7ab0dbba5",
        ),
    ],
    folder: "vits-piper-ru_RU-irina-medium-int8",
    file: "ru_RU-irina-medium.onnx",
    download: Model {
        name: "vits-piper-ru_RU-irina-medium-int8.tar.bz2",
        bytes: 21149417,
        sha256: "b0000a509f7551a80742eed5c43b8eb03f469cb9f0a42f6feee96ce0da0ebab8",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-ru_RU-irina-medium-int8.tar.bz2",
    },
};
// The archive, ONNX model and token table each have a content pin.
// The release uses the same naming convention for all ten Piper voices.
macro_rules! piper_voice {
    ($label:literal, $details:literal, $language:literal, $stem:literal,
     $archive_bytes:literal, $archive_hash:literal, $onnx_bytes:literal, $onnx_hash:literal,
     $tokens_bytes:literal, $tokens_hash:literal) => {
        Archive {
            label: $label,
            details: $details,
            languages: $language,
            folder: concat!("vits-piper-", $stem, "-int8"),
            file: concat!($stem, ".onnx"),
            download: Model {
                name: concat!("vits-piper-", $stem, "-int8.tar.bz2"),
                bytes: $archive_bytes,
                sha256: $archive_hash,
                url: concat!("https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-", $stem, "-int8.tar.bz2"),
            },
            files: &[
                (concat!($stem, ".onnx"), $onnx_bytes, $onnx_hash),
                ("tokens.txt", $tokens_bytes, $tokens_hash),
            ],
        }
    };
}
const FABER: Archive = piper_voice!(
    "Faber · PT", "Piper · Brazilian Portuguese · 21 MB", "pt", "pt_BR-faber-medium",
    21336772, "dbc8b1d7d729fd417ea78a350ed35696c928770ac93513d3f507bd4e88eee3fd",
    18681781, "ee093c2dff254412682496508241ff50ade0cd356288cce1ee1617532fa9fd63",
    907, "2619c1a9de1bcf928162f40c583caf39368cfd6b2340c7bcad51dc634411ec36"
);
const PIM: Archive = piper_voice!(
    "Pim · NL", "Piper · Dutch · 21 MB", "nl", "nl_NL-pim-medium",
    21127183, "10433635e34020dced7067b84880c2c7b91c1b9b861e9be8b1a832ead891880e",
    19329159, "2e199c910d9c14058d41e097ae6601631cadfbf3cd649325cf53ce3e85d729ff",
    968, "e8a50ae0c75612d18cfcf3f90800dca79f961e3ed97f9574f3535194469187fd"
);
const GOSIA: Archive = piper_voice!(
    "Gosia · PL", "Piper · Polish · 21 MB", "pl", "pl_PL-gosia-medium",
    21109262, "72acac4c4b031725c41a61b3af0314a3d30e1ec2cd83ee410ea5f9e6d2d9d4fb",
    18681768, "1655002e59aa148cf1039b5fc652301fc0ad94372aee4cdc7954b03fb2a959ff",
    907, "2619c1a9de1bcf928162f40c583caf39368cfd6b2340c7bcad51dc634411ec36"
);
const LISA: Archive = piper_voice!(
    "Lisa · SV", "Piper · Swedish · 21 MB", "sv", "sv_SE-lisa-medium",
    21122674, "8197eb923bd25b7801e594733fe4945f4cc86d7148339e696a3eb8758fc7162a",
    19320503, "1c6f151fcef00097a3efd4d619e1d63174ba9b2ce0da2dc1725b369c4359c992",
    940, "ef3a7e4a8d1af0c9d4dc45aaae1a6242ebe24a7ed6f3d025a49eb29682784c6d"
);
const LADA: Archive = piper_voice!(
    "Lada · UK", "Piper · Ukrainian · 13 MB", "uk", "uk_UA-lada-x_low",
    13332976, "5ba331ec01c811d605951c30ad7f9f57dfe87aaaefb9295c83012867db14a91a",
    7855972, "51060a5b3efb76c74f715e8abf681823470d6b7fcbc0adfd26fae4452d48c1f7",
    763, "42d1a69ed2b91a51928a711aa228ed9f3dc021c6d359a3e9c4f37eb1d20f80bd"
);
const JIRKA: Archive = piper_voice!(
    "Jirka · CS", "Piper · Czech · 21 MB", "cs", "cs_CZ-jirka-medium",
    21002417, "45377b35ce823eaac5d76a5530b48fb5ad386a4e07db6ff36aa7c417d6bd0a6d",
    18579711, "29f4b76a62b985301237b341fcb0064b5ec957d3916159dd95e9e6abb9c4e571",
    954, "620e1aecf1a68fea3ba5850d137b0138fa2037c9b372dad13b95a2a215d0849a"
);
const HARRI: Archive = piper_voice!(
    "Harri · FI", "Piper · Finnish · 21 MB", "fi", "fi_FI-harri-medium",
    20984753, "b69b4c4465787dd4b9778d16b812ed7577a4051551cd87b88e0762309499c3c5",
    18579714, "fd6607793dd7a6d912ea9cd2924d410163329b8408cb7910a3c5088078deaa02",
    921, "87c8ef66eae5473ed0cc0366b3964c736ca6c5f676c979522ea31234e47430b9"
);
const RAPUNZELINA: Archive = piper_voice!(
    "Rapunzelina · EL", "Piper · Greek · 21 MB", "el", "el_GR-rapunzelina-low",
    21090546, "1fbab58d6380dda2a392ef531de89e8d1202d2dca804db7ebcff5be2b30c823a",
    18555545, "80c2f9736ea0827aeb63c90257c38e2a280e98dec2777c5aa3b6f42ac1823062",
    763, "42d1a69ed2b91a51928a711aa228ed9f3dc021c6d359a3e9c4f37eb1d20f80bd"
);
const KAREEM: Archive = piper_voice!(
    "Kareem · AR", "Piper · Jordanian Arabic · 21 MB", "ar", "ar_JO-kareem-medium",
    20968771, "215910431bbe8236b77242b19d869a4eda6073e9cd424bec45b6d4a59a790d82",
    18579711, "71ff7b08354a3c9a15859fdb9533499bc51df6b431867773a864f8c9c7c3c9a1",
    954, "620e1aecf1a68fea3ba5850d137b0138fa2037c9b372dad13b95a2a215d0849a"
);
const VAIS1000: Archive = piper_voice!(
    "VAIS1000 · VI", "Piper · Vietnamese · 22 MB", "vi", "vi_VN-vais1000-medium",
    21574925, "60e8b82a27cfb9bfa527f5789f0879d02ec73a7397659973b937c823c326d5dd",
    18579717, "93629ce587c330f3da1f62c691175f2fbe3f1aa4d84f9a05239cb2fd97b9da95",
    921, "87c8ef66eae5473ed0cc0366b3964c736ca6c5f676c979522ea31234e47430b9"
);
impl Asr {
    pub(super) fn archive(self) -> Option<&'static Archive> {
        match self {
            Self::OmniLarge => Some(&OMNI_LARGE),
            Self::ParakeetV3 => Some(&PARAKEET_V3),
            Self::Cohere => Some(&COHERE),
            Self::Omni => Some(&OMNI),
            Self::Sense => Some(&SENSE),
            Self::Moonshine => Some(&MOONSHINE),
            Self::Parakeet => Some(&PARAKEET),
            Self::FastConformer => Some(&FASTCONFORMER),
            Self::Zipformer => Some(&ZIPFORMER),
            Self::Dolphin => Some(&DOLPHIN),
            Self::Citrinet => Some(&CITRINET),
            _ => None,
        }
    }
}
impl Voice {
    pub(super) fn archive(self) -> Option<&'static Archive> {
        match self {
            Self::Dfki => Some(&DFKI),
            Self::Fahrettin => Some(&FAHRETTIN),
            Self::Fettah => Some(&FETTAH),
            Self::Lessac => Some(&LESSAC),
            Self::Thorsten => Some(&THORSTEN),
            Self::Siwis => Some(&SIWIS),
            Self::Davefx => Some(&DAVEFX),
            Self::Paola => Some(&PAOLA),
            Self::Irina => Some(&IRINA),
            Self::Faber => Some(&FABER),
            Self::Pim => Some(&PIM),
            Self::Gosia => Some(&GOSIA),
            Self::Lisa => Some(&LISA),
            Self::Lada => Some(&LADA),
            Self::Jirka => Some(&JIRKA),
            Self::Harri => Some(&HARRI),
            Self::Rapunzelina => Some(&RAPUNZELINA),
            Self::Kareem => Some(&KAREEM),
            Self::Vais1000 => Some(&VAIS1000),
            _ => None,
        }
    }
}
