# CLI arrange: GUI-only plate print-sequence locks

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `OrcaSlicer.cpp:5688-5727`: the global arrange of the CLI skips only plates that the project
  locks.
- `ArrangeJob.cpp:346-354`, which also locks plates with their own print sequence, runs in the GUI
  only.

## Port

| Upstream | Ares |
| --- | --- |
| GUI plate locks (`ArrangeJob.cpp:346-354`) | `plater::arrange_job::PlaterSession::arrange_job` |
