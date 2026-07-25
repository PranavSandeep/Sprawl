<h1>SPRAWL</h1>
<h3>Windows search tool</h3>


Welcome, spider people. 🕷

Sprawl is an open source windows search tool prioritising speed and effeciency.

That's about all I can describe about this so next!

<h2>Installation</h2>
Just clone the repo and run <code>cargo run .</code> in the folder or download the prebuilt binaries from releases. 

Then run <b>sprawl.exe</b> as administrator.
You'll see a console:

```
Sprawl interactive console. Type `help` for commands, `exit` to quit.
sprawl>
```
 
### Commands
 
| Command             | Description                                      |
|----------------------|---------------------------------------------------|
| `init <folder>`      | Build (or rebuild) the search index for `<folder>` |
| `search <name>`      | Search the index for files matching `<name>`       |
| `help`                | Show the command list                              |
| `exit` / `quit`       | Leave the console       




<h2>One Shot mode(legacy)</h2>
 
You can still run a single command without entering the console, e.g. from a
shortcut or another program:
 
```
sprawl init C:\Projects
```


<h3>God, I can't believe I am saying this but</h3>
You obviously need to init it in a directory to search for the files there. And you can only search for files in that directory.

 KThanxBye
