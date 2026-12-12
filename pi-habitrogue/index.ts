import { appendFileSync, mkdirSync } from "node:fs";
import { randomUUID } from "node:crypto";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

export function createReporter(options: { inboxPath: string; env: Record<string, string | undefined> }) {
	return (pi: ExtensionAPI) => {
		let succeededEdits = 0;
		let failedEdits = 0;

		pi.on("tool_execution_end", (event) => {
			if (event.toolName !== "edit" && event.toolName !== "write") return;
			if (event.isError) failedEdits++;
			else succeededEdits++;
		});

		pi.on("agent_settled", (event, ctx) => {
			const counts = { succeededEdits, failedEdits };
			succeededEdits = 0;
			failedEdits = 0;
			// habitrogue must never break pi, so a lost line is the accepted failure mode.
			try {
				const line = {
					id: randomUUID(),
					ts: new Date().toISOString(),
					type: "agent_settled",
					sessionId: ctx.sessionManager.getSessionId(),
					cwd: ctx.cwd,
					aborted: event.aborted,
					isChild: options.env.PI_SUBAGENT_CHILD === "1",
					...counts,
				};
				mkdirSync(dirname(options.inboxPath), { recursive: true });
				appendFileSync(options.inboxPath, `${JSON.stringify(line)}\n`);
			} catch {}
		});
	};
}

export default createReporter({
	inboxPath: join(homedir(), ".local", "share", "habitrogue", "inbox.jsonl"),
	env: process.env,
});
