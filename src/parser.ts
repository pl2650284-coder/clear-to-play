import type { Priority } from "./types";

export interface ParsedTaskInput {
  title: string;
  priority: Priority;
  weight: number;
  priorityFromSyntax: boolean;
  weightFromSyntax: boolean;
}

/**
 * Parses quick keyboard syntax:
 *   "!完成报告 #3"  -> priority: "must", weight: 3, title: "完成报告"
 *   "！背单词"      -> priority: "must", weight: defaultWeight, title: "背单词"
 *   "整理桌面 #2"   -> priority: defaultPriority, weight: 2, title: "整理桌面"
 */
export function parseQuickTaskInput(
  raw: string,
  defaultPriority: Priority,
  defaultWeight: number
): ParsedTaskInput {
  let working = raw.trim();
  let priority: Priority = defaultPriority;
  let weight = defaultWeight;
  let priorityFromSyntax = false;
  let weightFromSyntax = false;

  // Leading ! or ！ sets must-do priority
  if (working.startsWith("!") || working.startsWith("！")) {
    priority = "must";
    priorityFromSyntax = true;
    working = working.slice(1).trimStart();
  }

  // Trailing or inline #1..#5 sets weight
  const weightMatch = working.match(/(?:^|\s)[#＃]([1-5])(?=\s|$)/);
  if (weightMatch) {
    weight = Number(weightMatch[1]);
    weightFromSyntax = true;
    working = working.replace(weightMatch[0], " ").replace(/\s+/g, " ").trim();
  }

  return {
    title: working,
    priority,
    weight,
    priorityFromSyntax,
    weightFromSyntax,
  };
}
