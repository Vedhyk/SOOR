---
description: Extract verified Git commits and Before->After metrics to append a reusable breakthrough story.
---

# Workflow: Record Breakthrough Story

1. Run `git log --oneline --date=short --format="%ad %h %s"` covering the symptom-patching phase through breakthrough promotion.
2. Verify metrics directly from `.agents/scratch/baseline.json`, `.agents/scratch/candidate.json`, and `.agents/scratch/benchmark_diff.json`. Never invent test counts or retry counts not logged in Git.
3. Fill `templates/breakthrough_story_template.md` and append to `docs/research/comfort-zone-breakthrough-stories.md` (create the file if missing).
4. Note any new trigger signature worth adding to `hooks/strike_tracker.py` or domain playbook.
