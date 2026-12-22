"""Allow ``python3 -m rattle_libs ...``."""

import sys

from rattle_libs.cli import main

if __name__ == "__main__":
    sys.exit(main())
