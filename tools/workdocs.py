"""Where the working documents are: outside this repo, in ../private/docs (or the folder PIXBOTS_DOCS names)."""
import os


def path(name):
    return os.path.join(os.environ.get("PIXBOTS_DOCS") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "private", "docs"), name)
