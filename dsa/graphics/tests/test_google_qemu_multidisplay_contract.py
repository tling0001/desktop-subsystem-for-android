from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def test_google_qemu_is_not_mistaken_for_dsa_renderer_abi():
    doc = (ROOT / "docs-qemu-google-multiwindow.md").read_text()
    assert "stream_renderer_*" in doc
    assert "dsa_gfx_*" in doc
    assert "not interchangeable" in doc


def test_multi_display_callback_contract_is_documented_and_exported():
    header = (ROOT / "dsa/graphics/host/dsa_gfx_backend.h").read_text()
    doc = (ROOT / "docs-qemu-google-multiwindow.md").read_text()
    assert "dsa_gfx_set_display_callbacks2" in header
    assert "stable, unique display ID" in doc
    assert "Input from each native window" in doc


def test_google_emulator_build_workflow_builds_both_separate_artifacts():
    workflow = (ROOT / ".github/workflows/build-google-emulator.yml").read_text()
    script = (ROOT / ".github/scripts/qemu-google/build-emulator.ps1").read_text()
    assert "Build Android Emulator QEMU" in workflow
    assert "Build DSA multi-display gfxstream host renderer" in workflow
    assert "verify-emulator-source.ps1" in script
    assert "Upload DSA gfxstream host renderer" in workflow
