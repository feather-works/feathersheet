' Copia fórmulas e cola só os valores (PasteSpecial), depois sai do modo de cópia.
'@dados A1 = =2+3
'@dados A2 = =A1*10
'@espera C1 = 5
'@espera C2 = 50
'@espera D1 = FALSE
Sub Teste()
    Range("A1:A2").Copy
    Range("C1").PasteSpecial Paste:=xlPasteValues
    Application.CutCopyMode = False
    Range("D1").Value = Range("C2").HasFormula
End Sub
