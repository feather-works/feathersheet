' Copy com Destination, PasteSpecial só valores, CutCopyMode e CurrentRegion.Rows.Count.
'@dados A1 = 1 | =A1*10
'@dados A2 = 2 | =A2*10
'@espera D1 = 1
'@espera E2 = 20
'@espera G1 = 10
'@espera H1 = 2
'@espera H2 = FALSE
Sub Teste()
    Range("A1:B2").Copy Destination:=Range("D1")
    Range("B1:B2").Copy
    Range("G1").PasteSpecial Paste:=xlPasteValues
    Application.CutCopyMode = False
    Range("H1").Value = Range("A1").CurrentRegion.Rows.Count
    Range("H2").Value = Range("G1").HasFormula
End Sub
