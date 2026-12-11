' Application.Match/VLookup (sem WorksheetFunction) devolvem o erro em vez de parar: o teste com IsError.
'@dados A1 = Ana | 10
'@dados A2 = Bia | 20
'@dados A3 = Caio | 30
'@espera D1 = 2
'@espera D2 = não achou
'@espera D3 = 30
'@espera D4 = TRUE
Sub Teste()
    Dim p As Variant, v As Variant
    p = Application.Match("Bia", Range("A1:A3"), 0)
    If Not IsError(p) Then Range("D1").Value = p
    p = Application.Match("Zé", Range("A1:A3"), 0)
    If IsError(p) Then Range("D2").Value = "não achou"
    v = Application.VLookup("Caio", Range("A1:B3"), 2, False)
    Range("D3").Value = v
    Range("D4").Value = IsError(Application.VLookup("Zé", Range("A1:B3"), 2, 0))
End Sub
