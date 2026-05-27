"""
Export RaNER model from ModelScope to ONNX format for use with ort in CloudSafe.

Usage:
    pip install modelscope torch transformers onnx onnxruntime optimum
    python export_raner.py --output ./raner_onnx

This exports:
    - model.onnx  (the ONNX model file)
    - tokenizer.json  (HuggingFace tokenizer for tokenizers crate)
"""
import argparse
import json
import os
import shutil
from pathlib import Path

def export_raner(output_dir: str):
    output = Path(output_dir)
    output.mkdir(parents=True, exist_ok=True)

    print("Loading RaNER model from ModelScope...")
    from modelscope import AutoModelForTokenClassification, AutoTokenizer
    from modelscope.hub.snapshot_download import snapshot_download

    model_dir = snapshot_download("damo/nlp_raner_named-entity-recognition_chinese-base")
    print(f"Model downloaded to {model_dir}")

    model = AutoModelForTokenClassification.from_pretrained(model_dir)
    tokenizer = AutoTokenizer.from_pretrained(model_dir)

    model.eval()

    # Save tokenizer in the tokenizers crate format
    tokenizer.save_pretrained(str(output))
    print(f"Tokenizer saved to {output}")

    # Export to ONNX
    import torch

    dummy_input = tokenizer("测试文本", return_tensors="pt")
    input_names = ["input_ids", "attention_mask", "token_type_ids"]
    output_names = ["logits"]

    onnx_path = output / "model.onnx"
    with torch.no_grad():
        torch.onnx.export(
            model,
            tuple(dummy_input[k] for k in input_names),
            str(onnx_path),
            input_names=input_names,
            output_names=output_names,
            dynamic_axes={
                "input_ids": {0: "batch_size", 1: "sequence_length"},
                "attention_mask": {0: "batch_size", 1: "sequence_length"},
                "token_type_ids": {0: "batch_size", 1: "sequence_length"},
                "logits": {0: "batch_size", 1: "sequence_length"},
            },
            opset_version=14,
        )

    print(f"ONNX model saved to {onnx_path}")

    # Save label mapping
    id2label = model.config.id2label if hasattr(model.config, "id2label") else {}
    labels_path = output / "labels.json"
    with open(labels_path, "w", encoding="utf-8") as f:
        json.dump(id2label, f, ensure_ascii=False, indent=2)
    print(f"Label mapping saved to {labels_path}")

    # Print entity types
    print("\nRaNER entity types:")
    for idx, label in sorted(id2label.items()):
        if label != "O":
            print(f"  {idx}: {label}")

    file_size = os.path.getsize(onnx_path) / (1024 * 1024)
    print(f"\nDone! Model file size: {file_size:.1f} MB")
    print(f"Place both model.onnx and tokenizer.json in the CloudSafe model directory.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Export RaNER to ONNX")
    parser.add_argument("--output", default="./raner_onnx", help="Output directory")
    args = parser.parse_args()
    export_raner(args.output)
