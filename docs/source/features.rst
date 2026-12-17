Features
========

Workspaces
----------

Craic can open local projects and projects available through an SSH host.
Workspace colors make it easier to distinguish projects and remote systems.

Editing and files
-----------------

The file browser and editor provide syntax highlighting, spellchecking,
Markdown linting, search, and common file operations. Craic can preview
Markdown, reStructuredText, SVG, PDF, images, audio, video, SQLite databases, Jupyter notebooks,
fonts, and SafeTensors metadata without leaving the application.

Structured data
~~~~~~~~~~~~~~~

JSON-family files open in the code editor and provide a :guilabel:`Code` / :guilabel:`View`
switch in the file header. The structured view displays objects and arrays as a tree: the
document root starts expanded, while nested containers can be unfolded as needed. Container
rows show their item count, and scalar rows preserve the distinction between strings, numbers,
booleans, and ``null``.

The viewer supports:

* JSON files (``.json``).
* JSON with comments and trailing commas (``.jsonc``).
* Line-delimited JSON records (``.jsonl`` and ``.ndjson``). Each non-empty line must contain one
  JSON value.

Selecting :guilabel:`View` parses the editor's current contents, including unsaved changes. If
the contents are invalid, the viewer reports the format and source location of the error; switch
back to :guilabel:`Code` to correct it. CSV files use the related :guilabel:`Code` /
:guilabel:`Table` switch.

Git hosting and changes
-----------------------

The changes view combines repository status, diffs, staging, commits, pull and
push operations, and commit history. Hosting integrations support common
GitHub, GitLab, and Bitbucket workflows when their command-line tools and
credentials are available.

Containers
----------

The containers view exposes Docker and Compose operations for a workspace.
Remote workspaces run supported container commands on their SSH host.

Coding agents
-------------

Craic starts and resumes terminal sessions with Codex, Grok, AGY, and
OpenCode. Codex, AGY, OpenCode, and Ollama can also draft commit messages
and summarize sessions. Install and authenticate each provider before use.

.. warning::

   Craic enables automatic tool approval for new and resumed CLI sessions,
   including CLI calls that draft commits or summarize transcripts. Codex
   also runs without its sandbox. Use these features only with trusted
   workspaces and inputs. OpenCode still enforces explicit deny rules.

Keyboard shortcuts
------------------

Open the in-app shortcut window with :kbd:`Ctrl+?`. Frequently used global
shortcuts include:

.. list-table::
   :header-rows: 1
   :widths: 55 45

   * - Action
     - Shortcut
   * - Open a new window
     - :kbd:`Ctrl+N`
   * - Open preferences
     - :kbd:`Ctrl+,`
   * - Refresh repository status
     - :kbd:`Ctrl+R`
   * - Pull remote changes
     - :kbd:`Ctrl+P`
   * - Push local commits
     - :kbd:`Ctrl+U`
   * - Search the current editor
     - :kbd:`Ctrl+F`
