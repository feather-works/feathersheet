' IsNumeric, IsEmpty, IsDate, VarType, TypeName e StrComp num laço de validação.
'@dados A1 = 12
'@dados A2 = abc
'@dados A4 = 3.5
'@espera B1 = número
'@espera B2 = texto
'@espera B3 = vazio
'@espera B4 = número
'@espera C1 = 0
'@espera C2 = TRUE
'@espera C3 = String
'@espera C4 = FALSE
Sub Teste()
    Dim i As Long, v As Variant
    For i = 1 To 4
        v = Cells(i, 1).Value
        If IsEmpty(v) Then
            Cells(i, 2).Value = "vazio"
        ElseIf IsNumeric(v) Then
            Cells(i, 2).Value = "número"
        Else
            Cells(i, 2).Value = "texto"
        End If
    Next i
    Range("C1").Value = StrComp("abc", "ABC", vbTextCompare)
    Range("C2").Value = IsDate("2026-05-01")
    Range("C3").Value = TypeName("x")
    Range("C4").Value = IsNumeric("")
End Sub
