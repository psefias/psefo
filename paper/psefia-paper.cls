%% psefia-paper.cls — Custom Editorial Research Paper Class inspired by Psefia Books
%% Compatible with XeLaTeX + arXiv Submission System 1.5 (00README.json)
\NeedsTeXFormat{LaTeX2e}
\ProvidesClass{psefia-paper}[2026/12/18 v1.0 Psefia Editorial Research Paper Class]

\LoadClass[11pt,a4paper]{article}

\RequirePackage{fontspec}
\RequirePackage[top=0.95in,bottom=0.95in,left=0.92in,right=0.92in,headheight=22pt]{geometry}
\RequirePackage{microtype}
\RequirePackage{amsmath,amssymb,amsthm}
\RequirePackage{mathtools}
\RequirePackage{booktabs}
\RequirePackage{array}
\RequirePackage{tabularx}
\RequirePackage{float}
\RequirePackage[section]{placeins}
\RequirePackage{caption}
\RequirePackage{titlesec}
\RequirePackage{fancyhdr}
\RequirePackage[htt]{hyphenat}
\RequirePackage{graphicx}
\RequirePackage{xcolor}
\RequirePackage{tikz}
\usetikzlibrary{arrows.meta,positioning,shapes.geometric,fit,calc,backgrounds}
\RequirePackage[most]{tcolorbox}
\RequirePackage{listings}
\RequirePackage{enumitem}
\RequirePackage[numbers,sort&compress]{natbib}
\RequirePackage[colorlinks=true,linkcolor=psefiaCobalt,citecolor=psefiaCobalt,urlcolor=psefiaCobalt,pdftitle={Psefo: A Total Declarative Language and Exact-Rational Symbolic Kernel for Verifying Factual Claims Against Frozen Tabular Data},pdfauthor={Natalia Mesquita, Guilherme Baufaker Rego},pdfsubject={Programming Languages; Formal Verification; Neuro-Symbolic RLVR},pdfkeywords={Psefo, declarative verification, exact rational arithmetic, Kleene logic, RLVR, data provenance}]{hyperref}

%% ── Authentic Psefia Books & Psefia UI Editorial Palette ────────────────────
\definecolor{psefiaPaper}{HTML}{F5EDDA}
\definecolor{psefiaCream}{HTML}{FBF8F1}
\definecolor{psefiaInk}{HTML}{2A2420}
\definecolor{psefiaMuted}{HTML}{5D574F}
\definecolor{psefiaRule}{HTML}{D8CEBA}

\definecolor{psefiaCobalt}{HTML}{1F3F8F}
\definecolor{psefiaCobaltSoft}{HTML}{EEF2FA}

\definecolor{psefiaEmerald}{HTML}{155E38}
\definecolor{psefiaEmeraldSoft}{HTML}{EAF5EE}

\definecolor{psefiaOchre}{HTML}{B8913F}
\definecolor{psefiaOchreDark}{HTML}{8A6216}
\definecolor{psefiaOchreSoft}{HTML}{FAF3E2}

\definecolor{psefiaTerracotta}{HTML}{9C2B21}
\definecolor{psefiaTerracottaSoft}{HTML}{FAEEEC}

\definecolor{psefiaSlate}{HTML}{5B6B73}
\definecolor{psefiaSlateSoft}{HTML}{EFF3F5}

% Backward-compatible aliases
\colorlet{psefoBlue}{psefiaCobalt}
\colorlet{psefoInk}{psefiaInk}
\colorlet{psefoMuted}{psefiaMuted}
\colorlet{psefoCodeBg}{psefiaCream}
\colorlet{psefoRule}{psefiaRule}
\colorlet{psefoGreen}{psefiaEmerald}
\colorlet{psefoOchre}{psefiaOchreDark}
\colorlet{psefoTerracotta}{psefiaTerracotta}

%% ── Official Psefia Fonts (filename-loaded for arXiv portability) ───────────
\newcommand{\psefiaFontPath}{./fonts/}

\setmainfont{PsefiaSerif-Regular.ttf}[
  Path=\psefiaFontPath,
  BoldFont=PsefiaSerif-SemiBold.ttf,
  ItalicFont=PsefiaSerif-Italic.ttf,
  BoldItalicFont=PsefiaSerif-Italic.ttf
]
\setsansfont{PsefiaSans-Regular.ttf}[
  Path=\psefiaFontPath,
  BoldFont=PsefiaSans-Bold.ttf,
  ItalicFont=PsefiaSans-Regular.ttf,
  BoldItalicFont=PsefiaSans-SemiBold.ttf
]
\setmonofont{PsefiaMono-Regular.ttf}[
  Path=\psefiaFontPath,
  Scale=0.82,
  BoldFont=PsefiaMono-Bold.ttf,
  ItalicFont=PsefiaMono-Italic.ttf
]

%% ── Editorial Typography, Running Headers, and Captions ─────────────────────
\color{psefiaInk}
\renewcommand{\arraystretch}{1.16}
\setlength{\parskip}{0.25em}
\emergencystretch=1.8em
\newcolumntype{Y}{>{\raggedright\arraybackslash}X}

\titleformat{\section}
  {\sffamily\Large\bfseries\color{psefiaInk}}
  {\colorbox{psefiaCobaltSoft}{\textcolor{psefiaCobalt}{\,\thesection\,}}}
  {0.65em}{}
  [\vspace{-0.45em}\textcolor{psefiaRule}{\rule{\textwidth}{0.6pt}}]

\titleformat{\subsection}
  {\sffamily\large\bfseries\color{psefiaCobalt}}
  {\thesubsection}{0.6em}{}

\titleformat{\paragraph}[runin]
  {\sffamily\normalsize\bfseries\color{psefiaInk}}
  {}{0pt}{}[.]

\captionsetup[table]{position=top,skip=7pt,font={small,sf},labelfont={bf,color=psefiaCobalt}}
\captionsetup[figure]{position=bottom,skip=8pt,font={small,sf},labelfont={bf,color=psefiaCobalt}}

\pagestyle{fancy}
\fancyhf{}
\renewcommand{\headrulewidth}{0.5pt}
\renewcommand{\headrule}{\hbox to\headwidth{\color{psefiaRule}\leaders\hrule height \headrulewidth\hfill}}
\fancyhead[L]{\sffamily\footnotesize\textcolor{psefiaMuted}{PSEFO/1 · TOTAL DECLARATIVE CLAIM VERIFICATION}}
\fancyhead[R]{\sffamily\footnotesize\textcolor{psefiaCobalt}{\textbf{Psefia Research}}}
\fancyfoot[C]{\sffamily\footnotesize\textcolor{psefiaMuted}{\thepage}}

%% ── Cover-Inspired Editorial Title Block ────────────────────────────────────
\newcommand{\psefia@kicker}{PSEFIA RESEARCH · OPEN SPECIFICATION}
\newcommand{\psefia@subtitle}{}
\newcommand{\psefia@meta}{}
\newcommand{\psefiakicker}[1]{\renewcommand{\psefia@kicker}{#1}}
\newcommand{\psefiasubtitle}[1]{\renewcommand{\psefia@subtitle}{#1}}
\newcommand{\psefiameta}[1]{\renewcommand{\psefia@meta}{#1}}

\newcommand{\makeEditorialTitle}[3]{%
  % #1 = Title, #2 = Authors block, #3 = Date/Version pill
  \thispagestyle{plain}%
  \begin{tcolorbox}[
    enhanced,
    colback=psefiaPaper,
    colframe=psefiaRule,
    boxrule=0.7pt,
    arc=4pt,
    left=18pt,right=18pt,top=16pt,bottom=14pt,
    borderline north={3pt}{0pt}{psefiaCobalt},
    borderline south={1.5pt}{0pt}{psefiaOchre}
  ]
    {\sffamily\scriptsize\bfseries\textcolor{psefiaOchreDark}{\psefia@kicker}\hfill\textcolor{psefiaMuted}{#3}}\\[8pt]
    {\sffamily\LARGE\bfseries\color{psefiaInk}\raggedright #1\par}\vspace{10pt}
    \ifx\psefia@subtitle\@empty\else
      {\sffamily\normalsize\color{psefiaMuted}\raggedright \psefia@subtitle\par}\vspace{10pt}
    \fi
    {\color{psefiaRule}\hrule height 0.6pt}\vspace{10pt}
    {#2}
  \end{tcolorbox}
  \vspace{6pt}
}

%% ── Colored Editorial Panel Environments (Psefia Books Aesthetic) ───────────
\newtcolorbox{psefiaabstract}{
  enhanced,
  colback=psefiaCream,
  colframe=psefiaRule,
  borderline west={3pt}{0pt}{psefiaCobalt},
  boxrule=0.5pt,
  arc=3pt,
  left=12pt,right=12pt,top=10pt,bottom=10pt,
  title={\sffamily\small\bfseries\textcolor{psefiaCobalt}{ABSTRACT}},
  colbacktitle=psefiaCobaltSoft,
  coltitle=psefiaCobalt,
  attach title to upper=\par\vspace{4pt}
}

\newtcolorbox{psefiapanel}[2][psefiaCobalt]{
  enhanced,
  colback=psefiaCream,
  colframe=#1!45!psefiaRule,
  colbacktitle=#1!12!white,
  coltitle=#1!95!black,
  fonttitle=\sffamily\small\bfseries,
  title={#2},
  boxrule=0.6pt,
  arc=3pt,
  left=10pt,right=10pt,top=8pt,bottom=8pt,
  toptitle=4pt,bottomtitle=4pt
}

%% ── Color-Coded Formal Theorem / Proposition / Definition Callouts ──────────
\newtheorem{definition}{Definition}
\newtheorem{theorem}{Theorem}
\newtheorem{proposition}{Proposition}

\tcolorboxenvironment{definition}{
  enhanced,
  colback=psefiaOchreSoft,
  colframe=psefiaOchre!60!psefiaRule,
  borderline west={3pt}{0pt}{psefiaOchreDark},
  boxrule=0.5pt,arc=3pt,
  left=10pt,right=10pt,top=7pt,bottom=7pt,
  before skip=8pt,after skip=8pt
}

\tcolorboxenvironment{theorem}{
  enhanced,
  colback=psefiaCobaltSoft,
  colframe=psefiaCobalt!45!psefiaRule,
  borderline west={3pt}{0pt}{psefiaCobalt},
  boxrule=0.5pt,arc=3pt,
  left=10pt,right=10pt,top=7pt,bottom=7pt,
  before skip=8pt,after skip=8pt
}

\tcolorboxenvironment{proposition}{
  enhanced,
  colback=psefiaEmeraldSoft,
  colframe=psefiaEmerald!45!psefiaRule,
  borderline west={3pt}{0pt}{psefiaEmerald},
  boxrule=0.5pt,arc=3pt,
  left=10pt,right=10pt,top=7pt,bottom=7pt,
  before skip=8pt,after skip=8pt
}

%% ── Formal Inference Rule Helper ────────────────────────────────────────────
\newcommand{\infrule}[3]{%
  \begin{array}{@{}c@{}}
    \text{\sffamily\scriptsize\bfseries\textcolor{psefiaCobalt}{#1}}\\[2pt]
    \dfrac{\displaystyle #2}{\displaystyle #3}
  \end{array}%
}

%% ── Psefo Listings Style ────────────────────────────────────────────────────
\lstdefinelanguage{psefo}{
  morekeywords={psefo,claim,measure,period,universe,record,section,figure,import,
    covers,name,from,key,label,size,sum,value,count,unit,during,each,rounded,absent,because,
    is,of,by,in,to,for,across,total,share_of,over,rise,fall,change,previous,
    highest,lowest,bottom,top,without_ties,tied_with,except,where,and,or,not,
    at,engine,result,print,true,false,unproven,en,pt,es,fr,de,ja,zh},
  sensitive=true,
  morecomment=[l]{\#},
  morecomment=[l]{//},
  morestring=[b]"
}

\lstset{
  basicstyle=\ttfamily\small\color{psefiaInk},
  backgroundcolor=\color{psefiaCream},
  frame=single,
  rulecolor=\color{psefiaRule},
  frameround=tttt,
  xleftmargin=0.6em,
  xrightmargin=0.6em,
  aboveskip=0.9em,
  belowskip=0.9em,
  keywordstyle=\bfseries\color{psefiaCobalt},
  stringstyle=\color{psefiaEmerald},
  commentstyle=\itshape\color{psefiaMuted},
  showstringspaces=false,
  breaklines=true,
  columns=fullflexible,
  literate={ç}{{\c{c}}}1 {ã}{{\~a}}1 {á}{{\'a}}1 {é}{{\'e}}1 {ó}{{\'o}}1 {í}{{\'i}}1 {ú}{{\'u}}1 {ê}{{\^e}}1
}

\endinput
