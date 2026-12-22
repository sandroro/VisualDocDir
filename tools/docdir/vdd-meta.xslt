<?xml version="1.0" encoding="utf-8"?>
<!-- Shared by vdd-pdf.xslt and vdd-html.xslt: appendices (SCH-007) and the
     meta data of an element for the layouts card, table and compact, which
     its class.list chooses (vdd-card, vdd-table, vdd-compact; DOC-007). -->
<xsl:stylesheet version="2.0"
  xmlns:xsl="http://www.w3.org/1999/XSL/Transform"
  xmlns:xs="http://www.w3.org/2001/XMLSchema"
  xmlns:xhtml="http://www.w3.org/1999/xhtml"
  xmlns:vdd="urn:visualdocdir:template"
  xmlns:kdm="http://docdir.esg-gmbh.de/kdm"
  xmlns:bib="http://docdir.esg-gmbh.de/bibliography"
  xmlns:dd="http://docdir.esg-gmbh.de">

  <xsl:function name="vdd:de" as="xs:boolean">
    <xsl:param name="item"/>
    <xsl:sequence select="starts-with(string(($item/ancestor::dd:fragment/dd:item/dd:meta/dd:language)[last()]), 'de')"/>
  </xsl:function>

  <!-- letter of an appendix: in a collection of the class vdd-appendices the
       first document is the main one, the others are its appendices -->
  <xsl:function name="vdd:appendix" as="xs:string">
    <xsl:param name="item"/>
    <xsl:variable name="collection" select="$item/parent::dd:fragment/parent::dd:subfragments/parent::dd:fragment[tokenize(dd:item/dd:text/*[1]/@class, '\s+') = 'vdd-appendices']"/>
    <xsl:variable name="n" select="count($item/parent::dd:fragment/preceding-sibling::dd:fragment)"/>
    <xsl:sequence select="if ($collection and $n > 0) then codepoints-to-string(64 + $n) else ''"/>
  </xsl:function>

  <!-- card, table, compact or empty -->
  <xsl:function name="vdd:layout" as="xs:string">
    <xsl:param name="item"/>
    <xsl:variable name="classes" select="tokenize(string-join($item/dd:text/*/@class, ' '), '\s+')"/>
    <xsl:sequence select="string((for $l in ('card', 'table', 'compact') return $l[concat('vdd-', $l) = $classes])[1])"/>
  </xsl:function>

  <xsl:function name="vdd:kind" as="xs:string">
    <xsl:param name="item"/>
    <xsl:variable name="type" select="string($item/dd:meta/dd:type)"/>
    <xsl:sequence select="if (not(vdd:de($item))) then $type else if ($type = 'requirement') then 'Anforderung'
                          else if ($type = 'testcase') then 'Testfall' else $type"/>
  </xsl:function>

  <!-- the fields of the schemas as <m k label value tone/>, known ones in the
       order of the table below; DocDir's own fields are in its namespace, and
       it derives bib:* from kdm:* -->
  <xsl:function name="vdd:meta">
    <xsl:param name="item"/>
    <xsl:variable name="de" select="vdd:de($item)"/>
    <xsl:for-each select="$item/dd:meta/*[not(self::dd:*) and not(self::bib:* and ../kdm:*) and normalize-space(.) != '']">
      <xsl:sort select="count($vdd-tables/f[@k = local-name(current())]/preceding-sibling::f) + (if ($vdd-tables/f/@k = local-name()) then 0 else 1000)" data-type="number"/>
      <xsl:variable name="f" select="$vdd-tables/f[@k = local-name(current())]"/>
      <xsl:variable name="v" select="$vdd-tables/v[@k = string(current())]"/>
      <m k="{local-name()}" label="{if ($de and $f) then $f/@de else local-name()}" value="{if ($de and $v) then $v/@de else normalize-space(.)}" tone="{$v/@tone}"/>
    </xsl:for-each>
  </xsl:function>

  <!-- fields shown as badges in the title -->
  <xsl:function name="vdd:badges" as="xs:string*">
    <xsl:param name="item"/>
    <xsl:sequence select="if (vdd:layout($item) = 'table') then () else ('status', 'priority', 'result')"/>
  </xsl:function>

  <!-- fields and values of schemas/**/*.meta.item.rnc -->
  <xsl:variable name="vdd-tables">
    <f k="status" de="Status"/>
    <f k="priority" de="Priorität"/>
    <f k="level" de="Teststufe"/>
    <f k="automation" de="Ausführung"/>
    <f k="result" de="Ergebnis"/>
    <f k="verification" de="Nachweis"/>
    <f k="category" de="Art"/>
    <f k="release" de="Version"/>
    <f k="rationale" de="Begründung"/>
    <f k="abbr" de="Abkürzung"/>
    <f k="term" de="Begriff"/>
    <f k="desc" de="Erklärung"/>
    <f k="type" de="Art"/>
    <f k="author" de="Autor"/>
    <f k="publisher" de="Verlag"/>
    <f k="edition" de="Auflage"/>
    <f k="date" de="Datum"/>
    <f k="project" de="Projekt"/>
    <f k="number" de="Nummer"/>
    <f k="issue" de="Ausgabe"/>
    <f k="approvalNr" de="Freigabe"/>
    <f k="address" de="Ort"/>
    <f k="institution" de="Institution"/>
    <f k="organization" de="Organisation"/>
    <f k="journal" de="Zeitschrift"/>
    <f k="school" de="Hochschule"/>
    <f k="series" de="Reihe"/>
    <f k="volume" de="Band"/>
    <f k="pages" de="Seiten"/>
    <f k="note" de="Anmerkung"/>
    <v k="draft" de="Entwurf" tone="Open"/>
    <v k="proposed" de="vorgeschlagen" tone="Open"/>
    <v k="approved" de="freigegeben" tone="Done"/>
    <v k="implemented" de="umgesetzt" tone="Done"/>
    <v k="verified" de="nachgewiesen" tone="Done"/>
    <v k="rejected" de="abgelehnt" tone="Dropped"/>
    <v k="obsolete" de="überholt" tone="Dropped"/>
    <v k="must" de="muss" tone=""/>
    <v k="should" de="soll" tone=""/>
    <v k="could" de="kann" tone=""/>
    <v k="wont" de="wird nicht umgesetzt" tone=""/>
    <v k="inspection" de="Inspektion" tone=""/>
    <v k="analysis" de="Analyse" tone=""/>
    <v k="demonstration" de="Vorführung" tone=""/>
    <v k="test" de="Test" tone=""/>
    <v k="functional" de="funktional" tone=""/>
    <v k="non-functional" de="nicht funktional" tone=""/>
    <v k="interface" de="Schnittstelle" tone=""/>
    <v k="constraint" de="Randbedingung" tone=""/>
    <v k="unit" de="Modultest" tone=""/>
    <v k="integration" de="Integrationstest" tone=""/>
    <v k="system" de="Systemtest" tone=""/>
    <v k="acceptance" de="Abnahmetest" tone=""/>
    <v k="manual" de="manuell" tone=""/>
    <v k="automated" de="automatisiert" tone=""/>
    <v k="open" de="offen" tone="Open"/>
    <v k="passed" de="bestanden" tone="Done"/>
    <v k="failed" de="fehlgeschlagen" tone="Dropped"/>
    <v k="blocked" de="blockiert" tone="Dropped"/>
    <v k="book" de="Buch" tone=""/>
    <v k="article" de="Artikel" tone=""/>
  </xsl:variable>
</xsl:stylesheet>
