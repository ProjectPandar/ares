/** Worker requests of the configuration rules and the catalog facts they read. */
export type ConfigRuleWorkerRequest =
  | { id: number; kind: "platerConfigRuleSceneFacts"; sessionId: number }
  | {
      id: number;
      kind: "platerConfigRuleProjectFacts";
      sessionId: number;
      processConfig: string;
      filamentFacts: string;
    }
  | { id: number; kind: "configRules"; request: string }
  | { id: number; kind: "configRulePrinterKeys" }
  | { id: number; kind: "configRulePlateFilamentSelectors" };
