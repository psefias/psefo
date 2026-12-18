TEX = psefo-arxiv

.PHONY: all pdf arxiv clean

all: pdf

pdf: $(TEX).pdf

$(TEX).pdf: $(TEX).tex psefia-paper.cls references.bib figures/architecture.png
	xelatex -interaction=nonstopmode $(TEX).tex
	bibtex $(TEX)
	xelatex -interaction=nonstopmode $(TEX).tex
	xelatex -interaction=nonstopmode $(TEX).tex

# arXiv Submission System 1.5 bundle (flattened class + TTFs + 00README.json for XeLaTeX)
arxiv: $(TEX).pdf
	rm -rf .arxiv-stage $(TEX)-arxiv.tar.gz
	mkdir -p .arxiv-stage/figures
	cp $(TEX).tex $(TEX).bbl psefia-paper.cls references.bib 00README.json .arxiv-stage/
	cp figures/architecture.png .arxiv-stage/figures/
	cp fonts/PsefiaSerif-Regular.ttf fonts/PsefiaSerif-SemiBold.ttf fonts/PsefiaSerif-Italic.ttf \
	   fonts/PsefiaSans-Regular.ttf fonts/PsefiaSans-SemiBold.ttf fonts/PsefiaSans-Bold.ttf \
	   fonts/PsefiaMono-Regular.ttf fonts/PsefiaMono-Bold.ttf fonts/PsefiaMono-Italic.ttf \
	   fonts/OFL-*.txt .arxiv-stage/
	# Rewrite ./fonts/ -> ./ inside staged class so arXiv root lookup succeeds without subdirs
	sed -i.bak 's|./fonts/|./|g' .arxiv-stage/psefia-paper.cls && rm -f .arxiv-stage/psefia-paper.cls.bak
	tar -czf $(TEX)-arxiv.tar.gz -C .arxiv-stage .
	rm -rf .arxiv-stage

clean:
	rm -rf .arxiv-stage $(TEX).aux $(TEX).bbl $(TEX).blg $(TEX).log $(TEX).out $(TEX).toc $(TEX).pdf $(TEX)-arxiv.tar.gz
