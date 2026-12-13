import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";
import { createReporter } from "./index.ts";

type Handler = (event: any, ctx: any) => unknown;

function fakePi(options: { inboxPath: string; env?: Record<string, string> }) {
	const handlers = new Map<string, Handler[]>();
	const pi = {
		on(name: string, handler: Handler) {
			handlers.set(name, [...(handlers.get(name) ?? []), handler]);
		},
	};
	createReporter({ inboxPath: options.inboxPath, env: options.env ?? {} })(pi as any);
	const ctx = { cwd: "/work/project", sessionManager: { getSessionId: () => "session-1" } };
	return {
		async emit(event: { type: string; [key: string]: unknown }) {
			for (const handler of handlers.get(event.type) ?? []) await handler(event, ctx);
		},
		async toolEnd(toolName: string, isError = false) {
			await this.emit({ type: "tool_execution_end", toolCallId: "t", toolName, result: {}, isError });
		},
		async settle(aborted = false) {
			await this.emit({ type: "agent_settled", aborted });
		},
	};
}

function tempDir(t: TestContext) {
	const dir = mkdtempSync(join(tmpdir(), "habitrogue-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	return dir;
}

function tempInbox(t: TestContext) {
	return join(tempDir(t), "inbox.jsonl");
}

function readLines(path: string) {
	return readFileSync(path, "utf8")
		.split("\n")
		.filter((line) => line !== "")
		.map((line) => JSON.parse(line));
}

test("a settled run that edited a file appends one line with the documented fields", async (t) => {
	const inbox = tempInbox(t);
	const pi = fakePi({ inboxPath: inbox });

	await pi.toolEnd("edit");
	await pi.settle();

	const lines = readLines(inbox);
	assert.equal(lines.length, 1);
	const [line] = lines;
	assert.equal(typeof line.id, "string");
	assert.ok(line.id.length > 0);
	assert.ok(!Number.isNaN(Date.parse(line.ts)));
	assert.deepEqual(
		{ ...line, id: undefined, ts: undefined },
		{
			id: undefined,
			ts: undefined,
			type: "agent_settled",
			sessionId: "session-1",
			cwd: "/work/project",
			aborted: false,
			isChild: false,
			succeededEdits: 1,
			failedEdits: 0,
		},
	);
});

test("each settled run appends its own line with the edit/write counts of that run", async (t) => {
	const inbox = tempInbox(t);
	const pi = fakePi({ inboxPath: inbox });

	await pi.toolEnd("write");
	await pi.toolEnd("edit");
	await pi.toolEnd("edit", true);
	await pi.toolEnd("bash");
	await pi.toolEnd("read", true);
	await pi.settle();
	await pi.settle(true);

	const lines = readLines(inbox);
	assert.deepEqual(
		lines.map(({ aborted, succeededEdits, failedEdits }) => ({ aborted, succeededEdits, failedEdits })),
		[
			{ aborted: false, succeededEdits: 2, failedEdits: 1 },
			{ aborted: true, succeededEdits: 0, failedEdits: 0 },
		],
	);
	assert.notEqual(lines[0].id, lines[1].id);
});

test("a subagent child session still reports, flagged isChild", async (t) => {
	const inbox = tempInbox(t);
	const pi = fakePi({ inboxPath: inbox, env: { PI_SUBAGENT_CHILD: "1" } });

	await pi.toolEnd("edit");
	await pi.settle();

	const [line] = readLines(inbox);
	assert.equal(line.isChild, true);
	assert.equal(line.succeededEdits, 1);
});

test("a missing inbox directory is created, so pi work counts before the app first runs", async (t) => {
	const inbox = join(tempDir(t), "not", "yet", "inbox.jsonl");
	const pi = fakePi({ inboxPath: inbox });

	await pi.settle();

	assert.equal(readLines(inbox).length, 1);
});

test("an unwritable inbox location never throws into pi", async (t) => {
	const blocker = join(tempDir(t), "a-file");
	writeFileSync(blocker, "");
	const pi = fakePi({ inboxPath: join(blocker, "inbox.jsonl") });

	await pi.toolEnd("edit");
	await assert.doesNotReject(pi.settle());
});
