' Matriz lida da faixa (Range.Value), percorrida com LBound/UBound e escrita de volta.
'@dados A1 = 1 | 10
'@dados A2 = 2 | 20
'@dados A3 = 3 | 30
'@espera D1 = 60
'@espera D2 = 1 a 2
'@espera F1 = 100
'@espera F3 = 300
'@espera G2 = 20
Sub Teste()
    Dim arr As Variant, i As Long, s As Double
    arr = Range("A1:B3").Value
    For i = LBound(arr, 1) To UBound(arr, 1)
        s = s + arr(i, 2)
        arr(i, 1) = arr(i, 1) * 100
    Next i
    Range("D1").Value = s
    Range("D2").Value = LBound(arr, 1) & " a " & UBound(arr, 2)
    Range("F1:G3").Value = arr
End Sub
