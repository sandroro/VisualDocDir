<?xml version="1.0" encoding="utf-8"?>
<!-- PDF template of the VisualDocDir documents (DOC-006), used by docdir.toml:
     variables of the title page, appendices, the head of requirements and the
     layouts of vdd-meta.xslt for vdd.tex.
     DocDir includes it into its document.xslt (functions dd-pdf:*). -->
<xsl:stylesheet version="2.0"
  xmlns:xsl="http://www.w3.org/1999/XSL/Transform"
  xmlns:xhtml="http://www.w3.org/1999/xhtml"
  xmlns:dd-pdf="http://dd-pdf"
  xmlns:dd="http://docdir.esg-gmbh.de"
  xmlns:vdd="urn:visualdocdir:template"
  xmlns:req="urn:visualdocdir:schema:requirement">

  <!-- date: the latest date of the fragments of the document -->
  <xsl:template match="dd:item" mode="part-variables">
    <xsl:variable name="dates" select="parent::dd:fragment//dd:item/dd:meta/dd:date/string()"/>
    <xsl:text>vdd_alias={</xsl:text><xsl:value-of select="dd-pdf:escapeString(dd:alias)"/>
    <xsl:text>},
  vdd_date={</xsl:text><xsl:value-of select="max($dates)"/>
    <xsl:text>},
  vdd_revision={</xsl:text><xsl:value-of select="substring(parent::dd:fragment/@rev, 1, 12)"/>
    <xsl:text>},
  vdd_appendix={</xsl:text><xsl:value-of select="vdd:appendix(.)"/>
    <xsl:text>}</xsl:text>
  </xsl:template>

  <!-- a document with appendices: instead of the cover of a collection the
       first document starts the PDF, its table of contents lists the others -->
  <xsl:template match="/dd:fragment[tokenize(dd:item/dd:text/*[1]/@class, '\s+') = 'vdd-appendices']" priority="5">
    <xsl:variable name="documents" select="dd:subfragments/dd:fragment/dd:item"/>
    <xsl:text>\input preamble&#10;\mainlanguage[</xsl:text>
    <xsl:value-of select="dd-pdf:languageCode(dd:item/dd:meta/dd:language)"/>
    <xsl:text>]&#10;\def\vddAppendices{</xsl:text>
    <xsl:for-each select="$documents[vdd:appendix(.) != '']">
      <xsl:value-of select="concat('\vddAppendix{', vdd:appendix(.), '}{')"/>
      <xsl:apply-templates select="dd:text/xhtml:article/xhtml:h1[1]"/>
      <xsl:text>}</xsl:text>
    </xsl:for-each>
    <xsl:text>}&#10;\starttext&#10;</xsl:text>
    <xsl:apply-templates select="$documents"/>
    <xsl:text>&#10;\stoptext&#10;</xsl:text>
  </xsl:template>

  <!-- layouts of the meta data, chosen by class.list -->
  <xsl:template match="dd:item[vdd:layout(.) != '']" priority="6">
    <xsl:variable name="layout" select="vdd:layout(.)"/>
    <xsl:variable name="meta" select="vdd:meta(.)"/>
    <xsl:variable name="badges" select="$meta[@k = vdd:badges(current())]"/>
    <xsl:value-of select="concat('\vddHead', $layout, '{', dd-pdf:escapeString(vdd:kind(.)), '}{', dd-pdf:escapeString(dd:meta/dd:shortText), '}{')"/>
    <xsl:for-each select="$badges">
      <xsl:value-of select="concat('\vddBadge{vdd', if (@tone = '') then 'Grey' else @tone, '}{', dd-pdf:escapeString(@value), '}')"/>
    </xsl:for-each>
    <xsl:text>}&#10;</xsl:text>
    <xsl:next-match/>
    <xsl:value-of select="concat('\vddFoot', $layout, '{')"/>
    <xsl:for-each select="$meta except $badges">
      <xsl:value-of select="concat('\vddField', $layout, '{', dd-pdf:escapeString(@label), '}{', dd-pdf:escapeString(@value), '}')"/>
    </xsl:for-each>
    <xsl:text>}&#10;</xsl:text>
  </xsl:template>

  <!-- short text, status and priority are not part of DocDir's PDF -->
  <xsl:template match="dd:item[dd:meta/dd:type = 'requirement' and dd:text/(xhtml:p | xhtml:div) and vdd:layout(.) = '']" priority="5">
    <xsl:variable name="de" select="starts-with(string((ancestor::dd:fragment/dd:item/dd:meta/dd:language)[last()]), 'de')"/>
    <xsl:variable name="status" select="string(dd:meta/req:status)"/>
    <xsl:variable name="priority" select="string(dd:meta/req:priority)"/>
    <xsl:text>\vddRequirement{</xsl:text>
    <xsl:value-of select="dd-pdf:escapeString(dd:meta/dd:shortText)"/>
    <xsl:text>}{</xsl:text>
    <xsl:value-of select="if ($status = ('implemented', 'verified')) then 'vddDone'
                          else if ($status = ('rejected', 'obsolete')) then 'vddDropped' else 'vddOpen'"/>
    <xsl:text>}{</xsl:text>
    <xsl:value-of select="if ($de) then $vdd-labels/l[@k = $status] else $status"/>
    <xsl:text>}{</xsl:text>
    <xsl:value-of select="if ($de) then $vdd-labels/l[@k = $priority] else $priority"/>
    <xsl:text>}&#10;</xsl:text>
    <xsl:next-match/>
  </xsl:template>

  <!-- values of schemas/req.meta.item.rnc -->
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
