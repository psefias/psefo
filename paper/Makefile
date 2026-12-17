.PHONY: pdf arxiv clean

MAIN = psefo-arxiv

pdf: $(MAIN).pdf

$(MAIN).pdf: $(MAIN).tex references.bib figures/architecture.png
	pdflatex -interaction=nonstopmode $(MAIN).tex
	bibtex $(MAIN)
	pdflatex -interaction=nonstopmode $(MAIN).tex
	pdflatex -interaction=nonstopmode $(MAIN).tex

arxiv: $(MAIN).pdf
	tar -czf $(MAIN)-arxiv.tar.gz $(MAIN).tex $(MAIN).bbl references.bib figures/architecture.png

clean:
	rm -f $(MAIN).aux $(MAIN).bbl $(MAIN).blg $(MAIN).log $(MAIN).out $(MAIN).toc $(MAIN).pdf $(MAIN)-arxiv.tar.gz
