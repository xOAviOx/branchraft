export const planStyles = `
* { box-sizing: border-box; }
body {
  margin: 0;
  color: var(--vscode-editor-foreground);
  font: var(--vscode-font-size,13px)/1.55 var(--vscode-font-family);
  background: var(--vscode-editor-background);
}
main {
  --divider: var(--vscode-panel-border, var(--vscode-widget-border));
  max-width: 770px;
  margin: 0 auto;
  padding: 28px clamp(12px, 5vw, 42px) 32px;
  overflow-wrap: anywhere;
}
h1 { margin: 1px 0 0; font-size: 1.85em; line-height: 1.3; font-weight: 550; }
h2 { margin: 24px 0 8px; font-size: 1.08em; font-weight: 600; }
p { margin: 4px 0; }
small { font-size: .94em; }
small, p, footer, .state { color: var(--vscode-descriptionForeground); }
header, .controls, .next, .row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
header, .row, .next { justify-content: space-between; }
header > div:first-child, .row > div:first-child, .next > div:first-child { flex: 1 1 160px; min-width: 0; }
strong { font-weight: 600; }
.controls:empty, #status:empty { display: none; }
button, summary { cursor: pointer; font: inherit; }
button {
  background: var(--vscode-button-secondaryBackground);
  color: var(--vscode-button-secondaryForeground);
  padding: 4px 11px;
  border: 1px solid var(--vscode-button-border, transparent);
  border-radius: 3px;
}
button:hover { background: var(--vscode-button-secondaryHoverBackground); }
button.primary { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
button.primary:hover { background: var(--vscode-button-hoverBackground); }
button:disabled { cursor: progress; opacity: .65; }
button:focus-visible, summary:focus-visible { outline: 1px solid var(--vscode-focusBorder); outline-offset: 2px; }
button.link, summary { color: var(--vscode-textLink-foreground); }
button.link { background: none; border: 0; padding: 4px 0; }
button.link:hover { text-decoration: underline; }
nav { display: flex; flex-wrap: wrap; margin: 17px 0 20px; border-bottom: 1px solid var(--divider); gap: 17px; }
nav button { padding: 8px 0; background: none; color: var(--vscode-descriptionForeground); border: 0; border-bottom: 2px solid transparent; border-radius: 0; }
nav button:hover, nav button.current { color: var(--vscode-editor-foreground); background: none; }
nav button.current { border-color: var(--vscode-focusBorder); }
.next, .decision, #status {
  padding: 15px 17px;
  border-left: 3px solid var(--vscode-focusBorder);
  background: var(--vscode-textBlockQuote-background);
  margin: 0 0 15px;
}
.decision { border-color: var(--vscode-editorWarning-foreground); }
.decision h2 { margin: 5px 0; font-size: 1.24em; }
.decision .controls { margin-top: 13px; gap: 12px; }
.row { padding: 11px 0; border-bottom: 1px solid var(--divider); }
article { border-top: 1px solid var(--divider); padding: 12px 0; }
article.selected { border-left: 2px solid var(--vscode-focusBorder); padding-left: 12px; }
article > .row { border: none; padding: 0; }
.state { text-transform: capitalize; font-weight: 550; }
.pass { color: var(--vscode-testing-iconPassed); }
.warn, .issue, .decision small { color: var(--vscode-editorWarning-foreground); }
.end { text-align: right; }
code { font: var(--vscode-editor-font-size,12px) var(--vscode-editor-font-family); color: var(--vscode-textPreformat-foreground); }
details { padding: 6px 0; }
details + details { border-top: 1px solid var(--divider); }
footer { margin-top: 22px; border-top: 1px solid var(--divider); padding-top: 13px; font-size: .94em; }
@media (max-width: 390px) {
  main { padding-top: 16px; }
  nav { gap: 12px; }
  .next, .decision { padding: 12px; }
}
`;
