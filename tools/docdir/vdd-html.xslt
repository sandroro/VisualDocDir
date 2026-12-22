<?xml version="1.0" encoding="utf-8"?>
<!-- HTML template of the VisualDocDir documents (DOC-006), used by docdir.toml.
     DocDir includes it into its browser.xslt. The page of DocDir is built as
     usual (next-match) and then changed: colours, footer, German labels. -->
<xsl:stylesheet version="2.0"
  xmlns:xsl="http://www.w3.org/1999/XSL/Transform"
  xmlns:xhtml="http://www.w3.org/1999/xhtml"
  xmlns:dd="http://docdir.esg-gmbh.de"
  xmlns:vdd="urn:visualdocdir:template"
  xmlns:req="urn:visualdocdir:schema:requirement">

  <xsl:template match="dd:fragment" mode="top-level" priority="5">
    <xsl:variable name="page"><xsl:next-match/></xsl:variable>
    <xsl:apply-templates select="$page" mode="vdd">
      <xsl:with-param name="de" tunnel="yes" select="starts-with(string((ancestor-or-self::dd:fragment/dd:item/dd:meta/dd:language)[last()]), 'de')"/>
      <xsl:with-param name="title" tunnel="yes" select="normalize-space((dd:item/dd:text//xhtml:h1)[1])"/>
      <xsl:with-param name="appendix" tunnel="yes" select="vdd:appendix(dd:item)"/>
      <xsl:with-param name="date" tunnel="yes" select="string(max(.//dd:item/dd:meta/dd:date/string()))"/>
    </xsl:apply-templates>
  </xsl:template>

  <xsl:template match="@* | node()" mode="vdd">
    <xsl:copy><xsl:apply-templates select="@* | node()" mode="vdd"/></xsl:copy>
  </xsl:template>

  <xsl:template match="xhtml:title" mode="vdd">
    <xsl:param name="title" tunnel="yes"/>
    <xhtml:title><xsl:value-of select="$title"/></xhtml:title>
  </xsl:template>

  <xsl:template match="xhtml:article/xhtml:h1[1]" mode="vdd">
    <xsl:param name="appendix" tunnel="yes"/>
    <xsl:param name="de" tunnel="yes"/>
    <xsl:if test="$appendix != ''">
      <xhtml:div class="vdd-appendix"><xsl:value-of select="concat(if ($de) then 'Anhang ' else 'Appendix ', $appendix)"/></xhtml:div>
    </xsl:if>
    <xsl:copy><xsl:apply-templates select="@* | node()" mode="vdd"/></xsl:copy>
  </xsl:template>

  <!-- no child selectors: DocDir's HTML step escapes the character -->
  <xsl:template match="xhtml:head" mode="vdd">
    <xsl:copy>
      <xsl:apply-templates select="@* | node()" mode="vdd"/>
      <xhtml:style>
:root { --docdir-blue: #0b6e80; --background: #e9eef3; --paper: #ffffff; --foreground: #16202e; --color-dark: #e6f3f6; --color-muted: #5b6b7f; }
body { font-family: "Segoe UI", "DejaVu Sans", Arial, sans-serif; }
nav, footer { background: #051737; opacity: 1; }
nav { border-bottom: 2px solid #1fb6c6; }
nav:before { display: none; }
nav .nav-item .sections-toc { background-color: #14385a; }
footer { height: auto; font-size: small; color: #aeeef3; }
footer a { color: inherit; }
article { box-shadow: 0 1px 6px rgba(5, 23, 55, .25); margin-bottom: 4em; }
article h1, article h2, article h3 { color: #051737; }
article h1:first-of-type { color: #051737; }
article a { color: #0b6e80; }
th { background: #e6f3f6; }
th, td { border-color: #5b6b7f; }
pre { background-color: #f3f7fa; border-left: 3px solid #1fb6c6; }
p, dd { text-align: left; }
.vdd-req { display: flex; gap: .6em; align-items: baseline; margin-top: 1.6em; }
.vdd-req strong { flex: 1; color: #051737; }
.vdd-req span { font-size: x-small; padding: .1em .6em; border-radius: 1em; background: #e9eef3; color: #16202e; }
.vdd-req .done { background: #dcf3e5; color: #14532d; }
.vdd-req .open { background: #fdecd0; color: #7a4700; }
.vdd-req .dropped { background: #f7dcdc; color: #7a1f1f; }
.vdd-appendix { color: #0b6e80; font-weight: bold; }
.vdd-meta { margin: 1.2em 0; }
.vdd-meta em { font-style: normal; font-size: small; color: #5b6b7f; }
.vdd-meta .vdd-req { margin-top: 0; }
.vdd-fields { font-size: small; }
.layout-card { border: 1px solid #cfe3e8; border-left: 4px solid #1fb6c6; padding: 0 .8em; }
.layout-card .vdd-req { background: #e6f3f6; margin: 0 -.8em; padding: .4em .8em; }
.layout-card .vdd-fields { border-top: 1px solid #cfe3e8; padding: .4em 0; }
.layout-card .vdd-fields div, .layout-compact .vdd-fields div { display: inline-block; margin-right: 1.4em; }
.layout-card .vdd-fields em:after, .layout-compact .vdd-fields em:after { content: ": "; }
.layout-table .vdd-fields { display: table; width: 100%; border-collapse: collapse; }
.layout-table .vdd-fields div { display: table-row; }
.layout-table .vdd-fields em, .layout-table .vdd-fields span { display: table-cell; border: 1px solid #5b6b7f; padding: .1em .5em; }
.layout-table .vdd-fields em { width: 25%; background: #e6f3f6; color: #16202e; }
.layout-compact .vdd-fields { font-size: x-small; color: #5b6b7f; }
.layout-compact .vdd-fields em { font-size: inherit; }
@media print { nav, footer, .details { display: none; } article { box-shadow: none; } }
      </xhtml:style>
    </xsl:copy>
  </xsl:template>

  <!-- the documents are public: no "COMPANY CONFIDENTIAL; For internal use only" -->
  <xsl:template match="xhtml:footer" mode="vdd">
    <xsl:param name="de" tunnel="yes"/>
    <xsl:param name="date" tunnel="yes"/>
    <xhtml:footer>
      <xhtml:div>
        <xhtml:a href="https://github.com/sandroro/VisualDocDir">VisualDocDir</xhtml:a>
        <xsl:text> · GPL-3.0-or-later</xsl:text>
        <xsl:if test="$date != ''">
          <xsl:value-of select="concat(' · ', if ($de) then 'Stand ' else 'as of ', $date)"/>
        </xsl:if>
        <!-- filled by DocDir's script.js -->
        <xhtml:span id="hydra-jobset-name"/>
      </xhtml:div>
    </xhtml:footer>
  </xsl:template>

  <!-- labels DocDir writes in English only -->
  <xsl:template match="xhtml:strong/text()[. = ('Table ', 'Figure ', 'Contents')] | xhtml:em/text()[. = 'Reference ']" mode="vdd">
    <xsl:param name="de" tunnel="yes"/>
    <xsl:value-of select="if (not($de)) then . else if (. = 'Table ') then 'Tabelle ' else if (. = 'Figure ') then 'Abbildung '
                          else if (. = 'Contents') then 'Inhalt' else 'Referenz '"/>
  </xsl:template>

  <!-- layouts of the meta data, chosen by class.list (DOC-007) -->
  <xsl:template match="dd:item[vdd:layout(.) != '']" priority="6">
    <xsl:variable name="layout" select="vdd:layout(.)"/>
    <xsl:variable name="meta" select="vdd:meta(.)"/>
    <xsl:variable name="badges" select="$meta[@k = vdd:badges(current())]"/>
    <xhtml:div class="vdd-meta layout-{$layout}">
      <xhtml:div class="vdd-req">
        <xsl:if test="vdd:kind(.) != '' and $layout != 'compact'"><xhtml:em><xsl:value-of select="vdd:kind(.)"/></xhtml:em></xsl:if>
        <xhtml:strong><xsl:value-of select="dd:meta/dd:shortText"/></xhtml:strong>
        <xsl:for-each select="$badges">
          <xhtml:span class="{lower-case(@tone)}"><xsl:value-of select="@value"/></xhtml:span>
        </xsl:for-each>
      </xhtml:div>
      <xsl:next-match/>
      <xhtml:div class="vdd-fields">
        <xsl:for-each select="$meta except $badges">
          <xhtml:div><xhtml:em><xsl:value-of select="@label"/></xhtml:em><xhtml:span><xsl:value-of select="@value"/></xhtml:span></xhtml:div>
        </xsl:for-each>
      </xhtml:div>
    </xhtml:div>
  </xsl:template>

  <!-- head of a requirement: short text, status, priority -->
  <xsl:template match="dd:item[dd:meta/dd:type = 'requirement' and dd:text/(xhtml:p | xhtml:div) and vdd:layout(.) = '']" priority="5">
    <xsl:variable name="de" select="starts-with(string((ancestor::dd:fragment/dd:item/dd:meta/dd:language)[last()]), 'de')"/>
    <xsl:variable name="status" select="string(dd:meta/req:status)"/>
    <xsl:variable name="priority" select="string(dd:meta/req:priority)"/>
    <xhtml:div class="vdd-req">
      <xhtml:strong><xsl:value-of select="dd:meta/dd:shortText"/></xhtml:strong>
      <xsl:if test="$status != ''">
        <xhtml:span class="{if ($status = ('implemented', 'verified')) then 'done' else if ($status = ('rejected', 'obsolete')) then 'dropped' else 'open'}">
          <xsl:value-of select="if ($de) then $vdd-labels/l[@k = $status] else $status"/>
        </xhtml:span>
      </xsl:if>
      <xsl:if test="$priority != ''">
        <xhtml:span><xsl:value-of select="if ($de) then $vdd-labels/l[@k = $priority] else $priority"/></xhtml:span>
      </xsl:if>
    </xhtml:div>
    <xsl:next-match/>
  </xsl:template>

  <!-- values of schemas/req.meta.item.rnc, same as in vdd-pdf.xslt -->
  <xsl:variable name="vdd-labels">
    <l k="draft">Entwurf</l>
    <l k="proposed">vorgeschlagen</l>
    <l k="approved">freigegeben</l>
    <l k="implemented">umgesetzt</l>
    <l k="verified">nachgewiesen</l>
    <l k="rejected">abgelehnt</l>
    <l k="obsolete">überholt</l>
    <l k="must">muss</l>
    <l k="should">soll</l>
    <l k="could">kann</l>
    <l k="wont">wird nicht umgesetzt</l>
  </xsl:variable>
</xsl:stylesheet>
