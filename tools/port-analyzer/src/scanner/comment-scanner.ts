/**
 * Finds the comments that say that something is missing
 */

import type { CommentEntry, ActionableComment } from "../types.js";
import { ACTIONABLE_PATTERNS, JAVA_TODO } from "../config.js";
import { readComments } from "../utils/rust-parser.js";

export function extractComments(content: string, filePath: string): CommentEntry[] {
  return readComments(content).map((comment) => ({ file: filePath, ...comment }));
}

/** Returns null if the comment doesn't say that something is missing. */
export function classifyComment(comment: CommentEntry): ActionableComment | null {
  const content = comment.content.replace(JAVA_TODO, "");
  const match = ACTIONABLE_PATTERNS.find(({ pattern }) => pattern.test(content));
  return match ? { ...comment, category: match.category, severity: match.severity } : null;
}

export function findActionableComments(content: string, filePath: string): ActionableComment[] {
  return extractComments(content, filePath)
    .map(classifyComment)
    .filter((it) => it !== null);
}
