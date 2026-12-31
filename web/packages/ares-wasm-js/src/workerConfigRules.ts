import { configRulePlateFilamentSelectors, configRulePrinterKeys, configRules } from "./wasm/ares_wasm.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import type { ConfigRuleWorkerRequest } from "./configRuleProtocol.js";
import { sessionFor } from "./platerEdit.js";

/** Worker answers for the configuration rules and the catalog facts they read. */
export function handleConfigRuleRequest(
  request: ConfigRuleWorkerRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  switch (request.kind) {
    case "configRules":
      return [JSON.parse(configRules(request.request)), []];
    case "configRulePrinterKeys":
      return [JSON.parse(configRulePrinterKeys()), []];
    case "configRulePlateFilamentSelectors":
      return [JSON.parse(configRulePlateFilamentSelectors()), []];
    case "platerConfigRuleSceneFacts":
      return [JSON.parse(sessionFor(request.sessionId, sessions).configRuleSceneFacts()), []];
    case "platerConfigRuleProjectFacts":
      return [
        JSON.parse(
          sessionFor(request.sessionId, sessions).configRuleProjectFacts(request.processConfig, request.filamentFacts),
        ),
        [],
      ];
  }
}
