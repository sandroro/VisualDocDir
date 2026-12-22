<?xml version="1.0" encoding="utf-8"?>
<!-- PDF template of the VisualDocDir documents (DOC-006), used by docdir.toml:
     variables of the title page and the head of requirements for vdd.tex.
     DocDir includes it into its document.xslt (functions dd-pdf:*). -->
<xsl:stylesheet version="2.0"
  xmlns:xsl="http://www.w3.org/1999/XSL/Transform"
  xmlns:xhtml="http://www.w3.org/1999/xhtml"
  xmlns:dd-pdf="http://dd-pdf"
  xmlns:dd="http://docdir.esg-gmbh.de"
  xmlns:req="urn:visualdocdir:schema:requirement">

  <!-- date: the latest date of the fragments of the document -->
  <xsl:template match="dd:item" mode="part-variables">
    <xsl:variable name="dates" select="parent::dd:fragment//dd:item/dd:meta/dd:date/string()"/>
    <xsl:text>vdd_alias={</xsl:text><xsl:value-of select="dd-pdf:escapeString(dd:alias)"/>
    <xsl:text>},
  vdd_date={</xsl:text><xsl:value-of select="max($dates)"/>
    <xsl:text>},
  vdd_revision={</xsl:text><xsl:value-of select="substring(parent::dd:fragment/@rev, 1, 12)"/>
    <xsl:text>}</xsl:text>
  </xsl:template>

  <!-- short text, status and priority are not part of DocDir's PDF -->
  <xsl:template match="dd:item[dd:meta/dd:type = 'requirement' and dd:text/(xhtml:p | xhtml:div)]" priority="5">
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
