# Xlua documentation build config.
import os
import sys

sys.path.insert(0, os.path.abspath("."))

project = "Xlua"
copyright = "2026, Xlua contributors"
author = "Xlua contributors"

extensions = [
    "sphinx.ext.autodoc",
    "sphinx.ext.napoleon",
]

templates_path = ["_templates"]
exclude_patterns = ["_build", "Thumbs.db", ".DS_Store"]

html_theme = "furo"
html_title = "Xlua"
