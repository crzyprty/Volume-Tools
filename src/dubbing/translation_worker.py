"""Offline text worker. Model files are checked by the Rust parent first."""
import contextlib
import importlib.util
import json
import os
from pathlib import Path
import sys

directory = Path(sys.argv[1])
kind = directory.name
os.environ.update(HF_HUB_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1",
                  TOKENIZERS_PARALLELISM="false", HF_HUB_DISABLE_PROGRESS_BARS="1")
output = sys.stdout
seq2seq = kind in ("madlad-3b", "vox-06b", "mbart-50")


def helper(name):
    # Only load the exact upstream module pinned in translation_assets.rs.
    spec = importlib.util.spec_from_file_location(name, directory / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def load():
    global torch, tokenizer, model
    import torch
    from transformers import (AutoTokenizer, AutoModelForSeq2SeqLM,
                              AutoModelForImageTextToText, AutoModelForCausalLM)
    torch.set_num_threads(min(8, os.cpu_count() or 4))
    opts = dict(local_files_only=True, use_safetensors=True, dtype=torch.bfloat16)
    if kind == "plamo-08b":
        tokenizer = helper("tokenization_plamo").Plamo3Tokenizer.from_pretrained(directory, local_files_only=True)
        cls = helper("modeling_plamo").Plamo3ForCausalLM
    else:
        if kind == "vox-06b":
            helper("hf_textonly").register_t5gemma2_text_only()
        tokenizer_opts = {"fix_mistral_regex": True} if kind == "riva-4b" else {}
        tokenizer = AutoTokenizer.from_pretrained(directory, local_files_only=True, **tokenizer_opts)
        if seq2seq:
            cls = AutoModelForSeq2SeqLM
        elif kind == "gemma-4b" or kind.startswith("index-"):
            cls = AutoModelForImageTextToText
        else:
            cls = AutoModelForCausalLM
    model = cls.from_pretrained(directory, **opts).eval()


def translation_instruction(req):
    source, target, text = req["source_name"], req["target_name"], req["text"]
    if kind == "tower-7b":
        return f"Translate the following text from {source} into {target}.\n{source}: {text}\n{target}:"
    if kind == "tri-18b":
        tag = req["target"].split("-")[0]
        return f"Translate the following {source} text into {target}:\n{text} <{tag}>"
    if kind.startswith("hy15-"):
        return f"Translate the following segment into {target}, without additional explanation.\n\n{text}"
    if kind.startswith("hy2-"):
        return f"Translate the following text into {target}. Note that you should only output the translated result without any additional explanation:\n\n{text}"
    return f"Translate the following text into {target}. Output only the translation.\n\n{text}"


def mbart_tag(code):
    prefix = code.split("-")[0] + "_"
    return next(tag for tag in tokenizer.all_special_tokens if tag.startswith(prefix))


def translate(req):
    src, dst, text = req["source"], req["target"], req["text"]
    generation = {}
    if kind == "mbart-50":
        tokenizer.src_lang = mbart_tag(src)
        generation["forced_bos_token_id"] = tokenizer.convert_tokens_to_ids(mbart_tag(dst))
        inputs = tokenizer(text, return_tensors="pt")
    elif kind == "madlad-3b":
        inputs = tokenizer("<2" + dst + "> " + text, return_tensors="pt")
    elif kind == "vox-06b":
        tags = [tokenizer.convert_tokens_to_ids(t) for t in
                ("<src=" + req["from_tag"] + ">", "<tgt=" + req["to_tag"] + ">")]
        if any(t is None or t == tokenizer.unk_token_id for t in tags):
            raise ValueError("Unsupported language pair")
        ids = [tokenizer.bos_token_id, *tags, *tokenizer.encode(text, add_special_tokens=False), tokenizer.eos_token_id]
        inputs = {"input_ids": torch.tensor([ids])}
    else:
        args = {}
        messages = []
        if kind == "riva-4b":
            messages.append({"role": "system", "content": f"{src}-{dst}".lower()})
            content = text
        elif kind == "gemma-4b":
            content = [{"type": "text", "source_lang_code": src, "target_lang_code": dst, "text": text}]
        elif kind == "plamo-08b":
            content = text
            args["target_lang"] = {"zh": "zh-hans", "zh-TW": "zh-hant"}.get(dst, dst)
        else:
            content = translation_instruction(req)
            args["enable_thinking"] = False
        messages.append({"role": "user", "content": content})
        inputs = tokenizer.apply_chat_template(messages, add_generation_prompt=True,
                                               return_dict=True, return_tensors="pt", **args)
    offset = 0 if seq2seq else inputs["input_ids"].shape[-1]
    with torch.inference_mode():
        # PLaMo currently repeats the first token with the Transformers cache.
        ids = model.generate(**inputs, max_new_tokens=128, do_sample=False,
                             use_cache=kind != "plamo-08b", **generation)
    return tokenizer.decode(ids[0, offset:], skip_special_tokens=True).strip()


def reply(**fields):
    print(json.dumps(fields), file=output, flush=True)


with contextlib.redirect_stdout(sys.stderr):
    try:
        load()
    except Exception as exc:
        reply(error="Could not open model (" + type(exc).__name__ + "). Check runtime and RAM.")
        raise
    for line in sys.stdin:
        try:
            reply(text=translate(json.loads(line)))
        except Exception as exc:
            reply(error="Translation failed (" + type(exc).__name__ + "). Check language support and memory.")
            raise
