/**
 * Comment extraction and classification for the port-analyzer
 */

import type { CommentEntry, ActionableComment } from "../types.js";
import { ACTIONABLE_PATTERNS, SKIP_COMMENT_EXCLUSIONS } from "../config.js";

/**
 * Extract all comments from Rust source content
 */
export function extractComments(content: string, filePath: string): CommentEntry[] {
  const comments: CommentEntry[] = [];
  const lines = content.split("\n");

  let inBlockComment = false;
  let blockCommentStart = 0;
  let blockCommentContent: string[] = [];
  let blockCommentType: "block" | "doc-block" = "block";

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineNum = i + 1;

    if (inBlockComment) {
      const endIdx = line.indexOf("*/");
      if (endIdx !== -1) {
        blockCommentContent.push(line.substring(0, endIdx).trim());
        comments.push({
          file: filePath,
          line: blockCommentStart,
          type: blockCommentType,
          content: blockCommentContent.filter((l) => l.length > 0).join("\n"),
        });
        inBlockComment = false;
        blockCommentContent = [];

        const remaining = line.substring(endIdx + 2);
        if (remaining.trim()) {
          const moreComments = extractLineComments(remaining, filePath, lineNum);
          comments.push(...moreComments);
        }
      } else {
        let cleanedLine = line.trim();
        if (cleanedLine.startsWith("*")) {
          cleanedLine = cleanedLine.substring(1).trim();
        }
        blockCommentContent.push(cleanedLine);
      }
      continue;
    }

    // Check for doc block comments (/** ... */)
    const docBlockMatch = line.match(/\/\*\*(?!\*)/);
    if (docBlockMatch) {
      const startIdx = line.indexOf("/**");
      const endIdx = line.indexOf("*/", startIdx + 3);

      if (endIdx !== -1) {
        const commentContent = line.substring(startIdx + 3, endIdx).trim();
        if (commentContent) {
          comments.push({
            file: filePath,
            line: lineNum,
            type: "doc-block",
            content: commentContent,
          });
        }
      } else {
        inBlockComment = true;
        blockCommentStart = lineNum;
        blockCommentType = "doc-block";
        const afterStart = line.substring(startIdx + 3).trim();
        if (afterStart) {
          blockCommentContent.push(afterStart);
        }
      }
      continue;
    }

    // Check for regular block comments (/* ... */)
    const blockMatch = line.match(/\/\*(?!\*)/);
    if (blockMatch) {
      const startIdx = line.indexOf("/*");
      const endIdx = line.indexOf("*/", startIdx + 2);

      if (endIdx !== -1) {
        const commentContent = line.substring(startIdx + 2, endIdx).trim();
        if (commentContent) {
          comments.push({
            file: filePath,
            line: lineNum,
            type: "block",
            content: commentContent,
          });
        }
      } else {
        inBlockComment = true;
        blockCommentStart = lineNum;
        blockCommentType = "block";
        const afterStart = line.substring(startIdx + 2).trim();
        if (afterStart) {
          blockCommentContent.push(afterStart);
        }
      }
      continue;
    }

    // Check for line comments
    const moreComments = extractLineComments(line, filePath, lineNum);
    comments.push(...moreComments);
  }

  return comments;
}

/**
 * Extract line comments from a single line
 */
function extractLineComments(
  line: string,
  filePath: string,
  lineNum: number
): CommentEntry[] {
  const comments: CommentEntry[] = [];

  // Check for doc comments (/// or //!)
  const docMatch = line.match(/^\s*(\/\/\/|\/\/!)\s*(.*)/);
  if (docMatch) {
    if (docMatch[2].trim()) {
      comments.push({
        file: filePath,
        line: lineNum,
        type: "doc",
        content: docMatch[2].trim(),
      });
    }
    return comments;
  }

  // Check for regular line comments
  // Avoid matching inside strings by finding unquoted //
  let inString = false;
  let stringChar = "";
  let escaped = false;

  for (let j = 0; j < line.length - 1; j++) {
    const ch = line[j];
    const nextCh = line[j + 1];

    if (escaped) {
      escaped = false;
      continue;
    }

    if (ch === "\\") {
      escaped = true;
      continue;
    }

    if (!inString && (ch === '"' || ch === "'")) {
      inString = true;
      stringChar = ch;
      continue;
    }

    if (inString && ch === stringChar) {
      inString = false;
      continue;
    }

    if (!inString && ch === "/" && nextCh === "/") {
      const commentContent = line.substring(j + 2).trim();
      if (commentContent) {
        comments.push({
          file: filePath,
          line: lineNum,
          type: "line",
          content: commentContent,
        });
      }
      break;
    }
  }

  return comments;
}

/**
 * Classify a comment as actionable or not
 *
 * Returns ActionableComment if the comment matches any actionable pattern,
 * null otherwise.
 *
 * FIXES APPLIED:
 * - Skip comments use SKIP_COMMENT_EXCLUSIONS to avoid false positives
 */
export function classifyComment(comment: CommentEntry): ActionableComment | null {
  for (const { pattern, category, severity } of ACTIONABLE_PATTERNS) {
    if (pattern.test(comment.content)) {
      // Check exclusion patterns for "skip" category
      if (category === "skip") {
        const isExcluded = SKIP_COMMENT_EXCLUSIONS.some((excl) =>
          excl.test(comment.content)
        );
        if (isExcluded) {
          continue;
        }
      }

      return {
        ...comment,
        category,
        severity,
      };
    }
  }
  return null;
}

/**
 * Extract and classify all actionable comments from content
 */
export function findActionableComments(
  content: string,
  filePath: string
): ActionableComment[] {
  const comments = extractComments(content, filePath);
  const actionable: ActionableComment[] = [];

  for (const comment of comments) {
    const classified = classifyComment(comment);
    if (classified) {
      actionable.push(classified);
    }
  }

  return actionable;
}
