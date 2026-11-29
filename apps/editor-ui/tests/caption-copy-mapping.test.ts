/**
 * The caption UI must never echo native filenames, hashes, codes, job IDs or
 * stage names. These tests pin the translation boundary.
 *
 * RUN: node --import tsx --test tests/caption-copy-mapping.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	CAPTION_COPY,
	friendlyCaptionError,
	friendlyCaptionStage,
	friendlyModelUpdate,
} from "../src/features/editor/captions/caption-copy";

const RAW_ERRORS = [
	"MODEL_CHECKSUM_MISMATCH: expected abc123def456, got 7890fedcba98",
	"IO_ERROR: error sending request for url (https://huggingface.co/model/resolve/main/file)",
	"CANCELLED: cancelled by user",
	"CAPTION_JOB_ALREADY_RUNNING",
	"unknown caption download job: caption-download-7f3a-4912",
	"ffmpeg spawn failed: No such file or directory (os error 2)",
	"caption download worker failed: join error",
	"TRANSCRIPTION_FAILED: inference failed at chunk 4",
];

test("raw native errors are never echoed to the user", () => {
	for (const raw of RAW_ERRORS) {
		const copy = friendlyCaptionError(raw);
		assert.ok(!copy.includes(raw), `echoed raw error: ${raw}`);
		assert.ok(!/MODEL_|IO_ERROR|CAPTION_JOB|ffmpeg|huggingface|caption-download-|abc123/i.test(copy),
			`internal detail leaked: ${copy}`);
		assert.ok(copy.length >= 10 && copy.endsWith("."));
	}
});

test("unknown errors degrade to a generic actionable message", () => {
	assert.equal(friendlyCaptionError(new Error("0xDEADBEEF at /tmp/octavius/file.gguf")), CAPTION_COPY.failure);
	assert.equal(friendlyCaptionError(null), CAPTION_COPY.genericError);
});

test("native stage names are translated to human phrases", () => {
	const stages = [
		"Initializing via Audio Analyzer",
		"Chunking Audio",
		"Processing Chunk 3/12",
		"Word-Level Alignment",
		"Analyzing Power Words",
		"Completed",
		"Failed",
	];
	for (const stage of stages) {
		const copy = friendlyCaptionStage(stage);
		assert.ok(!copy.includes(stage), `echoed stage: ${stage}`);
		assert.ok(!/analyzer|chunk|power word|word-level/i.test(copy), `internal stage leaked: ${copy}`);
	}
});

test("model events never surface engine state names or messages verbatim", () => {
	const installed = friendlyModelUpdate({ state: "Installed", message: "verified and installed", percent: 100 } as never);
	assert.equal(installed, CAPTION_COPY.readyContinuing);
	assert.ok(!installed?.includes("verified and installed"));

	const failed = friendlyModelUpdate({
		state: "Failed",
		message: "MODEL_CHECKSUM_MISMATCH: expected aaa, got bbb",
		percent: 0,
	} as never);
	assert.ok(failed && !failed.includes("MODEL_CHECKSUM_MISMATCH"));
	assert.ok(failed && !failed.includes("aaa"));
});

test("friendly copy contains no filenames, hashes, or jargon", () => {
	for (const value of Object.values(CAPTION_COPY)) {
		assert.ok(!/gguf|\.bin|sha256|whisper|llm|MODEL_|ffmpeg/i.test(value), `jargon in copy: ${value}`);
	}
});
