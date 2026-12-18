# Welcome screen

The welcome screen opens when `alder ui` is started without a project. It has two cards.

![Welcome screen after creating a project](../images/ui-welcome.png)

**Start**

- **New project…** asks for a template and a new `.toml` file name, writes the file, adds it to the recent list and opens it. Templates: FAR 23 light aircraft and FAR 25 transport (the synthetic examples, replace every number) and User-defined envelope (the commented starter that `alder new` writes). An existing file is never overwritten; the folder must already exist.
- **Open project…** reads a contract file, checks it like `alder validate` and lists the errors with the fix. A valid file is added to the recent list and opened.
- **Import from AVIDES…** and **Import from ORION…** go to the Import screen.

![Errors shown next to the field](../images/ui-welcome-error.png)

**Recent** lists the last ten projects, newest first, with the time since they were opened. A file that was moved or deleted shows "File not found". **Remove** drops the entry from the list; it never deletes the file.

The screen shows loading, empty ("No recent projects yet"), error and populated states in text.

## Opening the project

Creating a project, a valid **Open project…** and **Open** on a recent entry open the project in the running session and go to the Overview. A file with validation errors is not opened; the errors are listed next to the field. The recent list is updated first, so a project you could not open stays out of it.

## Where the list is kept

The recent list is `recent.json` in the `.alder` folder of your home folder (next to `plugins/`). It holds paths, project names and times, and stays on your computer. If the file is damaged the screen says so and still works; delete it to start a new list.
